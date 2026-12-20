//! The Cupertino navigator: a per-host route stack over
//! [`super::CupertinoPageTransition`] and the contained modal widgets
//! (WP-21-2/CUP-16).
//!
//! Flutter composition mirrored here: a `Navigator` owns an ordered
//! stack of routes (`widgets/navigator.dart`), `CupertinoTabView`
//! gives every tab its own navigator with its own routing table
//! (`cupertino/tab_view.dart:187-222`), `NavigatorPopHandler` forwards
//! system back to the *active* tab's navigator only, and route pushes
//! pair shared `Hero` tags between the outgoing and incoming routes
//! (`heroes.dart` `HeroController`, here the foundation
//! [`HeroRegistry`](bevy_ui_foundation::HeroRegistry)).
//!
//! Delimitations against Flutter, kept honest:
//!
//! * There is no second portal engine: the navigator host is the
//!   stacking context (Flutter's routes are overlay entries; a Bevy
//!   navigator host with absolute route children is the same shape),
//!   and dialog/modal routes keep presenting through their existing
//!   `bevy_ui_widgets` modal-dialog widgets.
//! * Route *results* (`Navigator.pop(result)` futures) have no Bevy
//!   counterpart; pops report through the
//!   [`CupertinoRoutePopped`] event instead.
//! * Restoration carries route identity (name + restoration id +
//!   kind + title snapshot, re-pushed through the named table), not
//!   Flutter's arbitrary `RestorationBucket` payloads — the foundation
//!   restoration store covers scroll offsets, which keep working
//!   inside routes unchanged.
//! * Hero flights pair by the hero tags each route *declares*
//!   ([`super::CupertinoPageRoute::hero_tag`] and siblings); the
//!   foundation `HeroRegistry` (inserted on the navigator host with
//!   [`CupertinoNavigator::hero_flights`]) still owns pairing the
//!   actual hero entities, exactly as its foundation docs describe.

use super::route::{
    CUPERTINO_DEFAULT_ROUTE_NAME, CupertinoDialogRoute, CupertinoModalPopupRoute,
    CupertinoPageRoute, CupertinoRoute, CupertinoRouteEntry, CupertinoRouteFactory,
    CupertinoRouteKind,
};
use super::{
    ChildOf, Commands, Component, CupertinoBackRequested, CupertinoBackSwipe,
    CupertinoPageTransition, CupertinoThemeData, Entity, Node, On, Query,
};
use crate::components::containment::{
    CupertinoActionSheetDismissed, CupertinoActionSheetState, CupertinoAlertDialogDismissed,
    CupertinoAlertDialogState,
};
use bevy::ecs::world::World;
use bevy::ui::{Display, Overflow, Val};
use bevy_ui_foundation::{EasingCurve, HeroFlightDirection, HeroRegistry, HeroTag, PopScope};

// ── Events ───────────────────────────────────────────────────────────────────

/// Emitted after a route was pushed onto a navigator stack
/// (Flutter's `NavigatorObserver.didPush`).
#[derive(bevy::ecs::event::EntityEvent, Debug, Clone, PartialEq, Eq)]
pub struct CupertinoRoutePushed {
    /// The navigator host (the event target).
    pub entity: Entity,
    /// The newly pushed route root.
    pub route: Entity,
    /// The route that was on top before the push, if any.
    pub previous: Option<Entity>,
    /// Name of the pushed route, if any.
    pub name: Option<String>,
    /// Kind of the pushed route.
    pub kind: CupertinoRouteKind,
}

/// Emitted when a route leaves a navigator stack
/// (Flutter's `NavigatorObserver.didPop` / `didRemove`).
///
/// `previous` is the route below the removed one (after a top pop:
/// the new current route).
#[derive(bevy::ecs::event::EntityEvent, Debug, Clone, PartialEq, Eq)]
pub struct CupertinoRoutePopped {
    /// The navigator host (the event target).
    pub entity: Entity,
    /// The removed route root.
    pub route: Entity,
    /// The route below the removed one, if any.
    pub previous: Option<Entity>,
    /// Name of the removed route, if any.
    pub name: Option<String>,
    /// Kind of the removed route.
    pub kind: CupertinoRouteKind,
}

/// Emitted after a route replaced the previous top of a navigator
/// stack (Flutter's `NavigatorObserver.didReplace`).
#[derive(bevy::ecs::event::EntityEvent, Debug, Clone, PartialEq, Eq)]
pub struct CupertinoRouteReplaced {
    /// The navigator host (the event target).
    pub entity: Entity,
    /// The replaced route root.
    pub old_route: Entity,
    /// The replacement route root.
    pub new_route: Entity,
    /// Name of the replacement route, if any.
    pub name: Option<String>,
    /// Kind of the replacement route.
    pub kind: CupertinoRouteKind,
}

/// Name/identity snapshot of one stack entry for restoration
/// (Flutter's route `settings.name` + restoration scope identity).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CupertinoRouteRestoration {
    /// Route name, if any.
    pub name: Option<String>,
    /// Restoration id inside the navigator scope, if any.
    pub restoration_id: Option<String>,
    /// Kind of the route.
    pub kind: CupertinoRouteKind,
    /// Page title, if any.
    pub title: Option<String>,
}

// ── Stack state ──────────────────────────────────────────────────────────────

/// Marker for a [`CupertinoNavigator`] host root.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoNavigatorMarker;

/// Route stack of a [`CupertinoNavigator`] host.
///
/// Pure stack math lives here (push/pop/pop-until, hero-tag pairing,
/// restoration snapshots) so it is testable without a world; the
/// `commands.queue` helpers below apply these operations to the live
/// component and drive the matching transitions and events.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct CupertinoNavigatorState {
    entries: Vec<CupertinoRouteEntry>,
    restoration_scope_id: Option<String>,
    active: bool,
}

impl Default for CupertinoNavigatorState {
    /// An empty, active stack without a restoration scope.
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            restoration_scope_id: None,
            active: true,
        }
    }
}

impl CupertinoNavigatorState {
    /// Creates an empty navigator stack in `restoration_scope_id`.
    #[must_use]
    pub const fn new(restoration_scope_id: Option<String>) -> Self {
        Self {
            entries: Vec::new(),
            restoration_scope_id,
            active: true,
        }
    }

    /// Stack entries, bottom first.
    #[must_use]
    pub fn entries(&self) -> &[CupertinoRouteEntry] {
        &self.entries
    }

    /// Number of routes on the stack.
    #[must_use]
    pub const fn depth(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when the stack is empty.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns `true` when a pop can succeed (more than the root route
    /// is present; Flutter's `Route.canPop` for stack purposes).
    #[must_use]
    pub const fn can_pop(&self) -> bool {
        self.entries.len() > 1
    }

    /// The current (top) route entry, if any.
    #[must_use]
    pub fn current(&self) -> Option<&CupertinoRouteEntry> {
        self.entries.last()
    }

    /// The current route root, if any.
    #[must_use]
    pub fn current_route(&self) -> Option<Entity> {
        self.current().map(|entry| entry.route)
    }

    /// The route below the current one, if any.
    #[must_use]
    pub fn previous(&self) -> Option<&CupertinoRouteEntry> {
        self.entries
            .len()
            .checked_sub(2)
            .and_then(|index| self.entries.get(index))
    }

    /// The route root below the current one, if any.
    #[must_use]
    pub fn previous_route(&self) -> Option<Entity> {
        self.previous().map(|entry| entry.route)
    }

    /// Entry at stack `index` (0 = root), if any.
    #[must_use]
    pub fn entry_at(&self, index: usize) -> Option<&CupertinoRouteEntry> {
        self.entries.get(index)
    }

    /// Whether `route` is in the stack.
    #[must_use]
    pub fn contains_route(&self, route: Entity) -> bool {
        self.entries.iter().any(|entry| entry.route == route)
    }

    /// Whether a route named `name` is in the stack.
    #[must_use]
    pub fn contains_name(&self, name: &str) -> bool {
        self.entries.iter().any(|entry| entry.is_named(name))
    }

    /// Route names of the whole stack, bottom first.
    #[must_use]
    pub fn route_names(&self) -> Vec<Option<String>> {
        self.entries
            .iter()
            .map(|entry| entry.name.clone())
            .collect()
    }

    /// Pushes `entry`; returns the route that was on top before it.
    pub fn push(&mut self, entry: CupertinoRouteEntry) -> Option<Entity> {
        let previous = self.current_route();
        self.entries.push(entry);
        previous
    }

    /// Pops the top entry unconditionally (Flutter's `Navigator.pop`
    /// without the root guard; embedded hosts may empty the stack).
    pub fn pop(&mut self) -> Option<CupertinoRouteEntry> {
        self.entries.pop()
    }

    /// Pops the top entry only when [`Self::can_pop`]
    /// (Flutter's `Navigator.maybePop`).
    pub fn maybe_pop(&mut self) -> Option<CupertinoRouteEntry> {
        if self.can_pop() { self.pop() } else { None }
    }

    /// Replaces the top entry with `entry`, returning the replaced
    /// entry (an empty stack simply pushes).
    pub fn push_replacement(&mut self, entry: CupertinoRouteEntry) -> Option<CupertinoRouteEntry> {
        if self.entries.is_empty() {
            self.entries.push(entry);
            None
        } else {
            let replaced = self.entries.pop();
            self.entries.push(entry);
            replaced
        }
    }

    /// Removes `route` wherever it sits in the stack.
    pub fn remove(&mut self, route: Entity) -> Option<CupertinoRouteEntry> {
        let index = self.entries.iter().position(|entry| entry.route == route)?;
        Some(self.entries.remove(index))
    }

    /// Removes the first (bottom-most) route named `name`.
    pub fn remove_by_name(&mut self, name: &str) -> Option<CupertinoRouteEntry> {
        let index = self.entries.iter().position(|entry| entry.is_named(name))?;
        Some(self.entries.remove(index))
    }

    /// Pops until the top route is named `name` (Flutter's
    /// `Navigator.popUntil` with a name predicate; the root always
    /// stays). Returns how many routes were popped.
    pub fn pop_until_name(&mut self, name: &str) -> usize {
        let mut popped = 0;
        while self.depth() > 1 && !self.current().is_some_and(|entry| entry.is_named(name)) {
            self.entries.pop();
            popped += 1;
        }
        popped
    }

    /// Pops until `route` is on top (root always stays). Returns how
    /// many routes were popped.
    pub fn pop_until_route(&mut self, route: Entity) -> usize {
        let mut popped = 0;
        while self.depth() > 1 && self.current().is_none_or(|entry| entry.route != route) {
            self.entries.pop();
            popped += 1;
        }
        popped
    }

    /// Hero tags shared between two routes, in `second` declaration
    /// order without duplicates (the pairing a push/pop flight flies).
    #[must_use]
    pub fn shared_hero_tags_between(first: &[HeroTag], second: &[HeroTag]) -> Vec<HeroTag> {
        let mut shared: Vec<HeroTag> = Vec::new();
        for tag in second {
            if first.contains(tag) && !shared.contains(tag) {
                shared.push(tag.clone());
            }
        }
        shared
    }

    /// Hero tags a push of `incoming` would pair with the current top.
    #[must_use]
    pub fn shared_hero_tags(&self, incoming: &[HeroTag]) -> Vec<HeroTag> {
        self.current().map_or_else(Vec::new, |top| {
            Self::shared_hero_tags_between(&top.hero_tags, incoming)
        })
    }

    /// Restoration scope id of this navigator, if any.
    #[must_use]
    pub fn restoration_scope_id(&self) -> Option<&str> {
        self.restoration_scope_id.as_deref()
    }

    /// Effective restoration bucket of `entry`: its restoration id,
    /// nested under the navigator scope when both are present
    /// (`scope/id`), else the id alone, else `None`.
    #[must_use]
    pub fn restoration_bucket(&self, entry: &CupertinoRouteEntry) -> Option<String> {
        let id = entry.restoration_id.as_ref()?;
        Some(
            self.restoration_scope_id
                .as_ref()
                .map_or_else(|| id.clone(), |scope| format!("{scope}/{id}")),
        )
    }

    /// Identity snapshot of the whole stack, bottom first.
    #[must_use]
    pub fn restoration_snapshot(&self) -> Vec<CupertinoRouteRestoration> {
        self.entries
            .iter()
            .map(|entry| CupertinoRouteRestoration {
                name: entry.name.clone(),
                restoration_id: entry.restoration_id.clone(),
                kind: entry.kind,
                title: entry.title.clone(),
            })
            .collect()
    }

    /// Whether this navigator is the active one for system-back
    /// purposes (Flutter's `NavigatorPopHandler(enabled:)`; tab
    /// scaffolds toggle it with the visible tab).
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Sets the active flag (tab scaffolds drive it on tab switches).
    pub const fn set_active(&mut self, active: bool) {
        self.active = active;
    }
}

// ── Routing table ────────────────────────────────────────────────────────────

/// Routing table stored on the navigator host (Flutter's `routes` map
/// plus `onGenerateRoute` / `onUnknownRoute` factories).
#[derive(Component, Clone)]
pub struct CupertinoNavigatorRoutes {
    /// Builder of the default (`"/"`) route, if any.
    pub initial_route: Option<CupertinoPageRoute>,
    /// Named page routes, in registration order.
    pub named_routes: Vec<(String, CupertinoPageRoute)>,
    /// Fallback generator consulted after the table (Flutter's
    /// `onGenerateRoute`).
    pub on_generate_route: Option<CupertinoRouteFactory>,
    /// Last-resort generator (Flutter's `onUnknownRoute`); returning
    /// `None` here means no push happens.
    pub on_unknown_route: Option<CupertinoRouteFactory>,
}

impl Default for CupertinoNavigatorRoutes {
    /// An empty routing table.
    fn default() -> Self {
        Self {
            initial_route: None,
            named_routes: Vec::new(),
            on_generate_route: None,
            on_unknown_route: None,
        }
    }
}

impl std::fmt::Debug for CupertinoNavigatorRoutes {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CupertinoNavigatorRoutes")
            .field("initial_route", &self.initial_route)
            .field("named_routes", &self.named_routes)
            .field(
                "on_generate_route",
                &self.on_generate_route.as_ref().map_or("none", |_| "some"),
            )
            .field(
                "on_unknown_route",
                &self.on_unknown_route.as_ref().map_or("none", |_| "some"),
            )
            .finish()
    }
}

impl CupertinoNavigatorRoutes {
    /// Resolves `name` to a page route in Flutter's search order:
    /// `"/"` via the initial-route builder, else the named table,
    /// else `onGenerateRoute`, else `onUnknownRoute`.
    #[must_use]
    pub fn resolve(&self, name: &str) -> Option<CupertinoPageRoute> {
        if name == CUPERTINO_DEFAULT_ROUTE_NAME
            && let Some(initial) = &self.initial_route
        {
            return Some(initial.clone());
        }
        if let Some((_, route)) = self
            .named_routes
            .iter()
            .find(|(route_name, _)| route_name == name)
        {
            return Some(route.clone());
        }
        if let Some(found) = self
            .on_generate_route
            .as_ref()
            .and_then(|generate| generate(name))
        {
            return Some(found);
        }
        self.on_unknown_route
            .as_ref()
            .and_then(|generate| generate(name))
    }

    /// Number of named routes in the table.
    #[must_use]
    pub const fn route_count(&self) -> usize {
        self.named_routes.len()
    }

    /// Pushes the route resolved for `name` (see [`Self::resolve`])
    /// onto `navigator`; returns the new route root, or `None` when
    /// no generator produced a route.
    #[must_use]
    pub fn push_named(
        &self,
        commands: &mut Commands,
        navigator: Entity,
        name: &str,
        theme: &CupertinoThemeData,
    ) -> Option<Entity> {
        let route = self.resolve(name)?;
        let mut route = route;
        if route.identity.settings.name.is_none() {
            route = route.name(name.to_owned());
        }
        Some(push_cupertino_page_route(commands, navigator, route, theme))
    }
}

// ── Navigator builder ────────────────────────────────────────────────────────

/// Fluent builder for a Cupertino navigator host (Flutter's
/// `Navigator` as configured by `CupertinoApp` / `CupertinoTabView`).
///
/// Spawning creates the stacking host, stores the routing table, and
/// mounts the initial (`"/"`) route settled when one resolves.
/// Push/pop at runtime go through the `commands.queue` helpers in this
/// module ([`push_cupertino_page_route`], [`pop_cupertino_route`],
/// [`push_named_cupertino_route`], …), which drive the current
/// route's transition out, reveal the route below, pair hero flights,
/// and emit the route events.
#[derive(Debug, Clone)]
pub struct CupertinoNavigator {
    routes: CupertinoNavigatorRoutes,
    restoration_scope_id: Option<String>,
    hero_flights: bool,
}

impl Default for CupertinoNavigator {
    /// An empty navigator (no initial route, no named routes).
    fn default() -> Self {
        Self {
            routes: CupertinoNavigatorRoutes::default(),
            restoration_scope_id: None,
            hero_flights: false,
        }
    }
}

impl CupertinoNavigator {
    /// Creates an empty navigator.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the builder of the default (`"/"`) route.
    #[must_use]
    pub fn initial_route(mut self, route: CupertinoPageRoute) -> Self {
        self.routes.initial_route = Some(route);
        self
    }

    /// Registers a named page route (Flutter's `routes` table).
    #[must_use]
    pub fn route(mut self, name: impl Into<String>, route: CupertinoPageRoute) -> Self {
        self.routes.named_routes.push((name.into(), route));
        self
    }

    /// Sets the fallback route generator (Flutter's
    /// `onGenerateRoute`).
    #[must_use]
    pub fn on_generate_route(mut self, generate: CupertinoRouteFactory) -> Self {
        self.routes.on_generate_route = Some(generate);
        self
    }

    /// Sets the last-resort route generator (Flutter's
    /// `onUnknownRoute`).
    #[must_use]
    pub fn on_unknown_route(mut self, generate: CupertinoRouteFactory) -> Self {
        self.routes.on_unknown_route = Some(generate);
        self
    }

    /// Sets the restoration scope id of this navigator (Flutter's
    /// `restorationScopeId`).
    #[must_use]
    pub fn restoration_scope_id(mut self, scope_id: impl Into<String>) -> Self {
        self.restoration_scope_id = Some(scope_id.into());
        self
    }

    /// Returns the restoration scope id, if any.
    #[must_use]
    pub fn restoration_scope(&self) -> Option<&str> {
        self.restoration_scope_id.as_deref()
    }

    /// Inserts a foundation [`HeroRegistry`] component on the host so
    /// push/pop pairings of declared hero tags queue real flights
    /// (route-kind durations 500/250/335 ms, `fastOutSlowIn`); the
    /// host registers the actual hero entities in it. Default
    /// `false`: without a registry on the host no flights are queued
    /// (hosts driving flights themselves read the declared tags from
    /// the route metadata).
    #[must_use]
    pub const fn hero_flights(mut self, enabled: bool) -> Self {
        self.hero_flights = enabled;
        self
    }

    /// Returns whether the host will carry a hero registry.
    #[must_use]
    pub const fn has_hero_flights(&self) -> bool {
        self.hero_flights
    }

    /// The routing table this builder will store on the host.
    #[must_use]
    pub const fn routes(&self) -> &CupertinoNavigatorRoutes {
        &self.routes
    }

    /// Spawns the navigator under `parent` and returns its host
    /// entity. The initial route (when one resolves for `"/"`) mounts
    /// settled as the stack root.
    #[must_use]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        let host = commands
            .spawn((
                CupertinoNavigatorMarker,
                CupertinoNavigatorState::new(self.restoration_scope_id.clone()),
                self.routes.clone(),
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    overflow: Overflow::clip(),
                    ..Node::default()
                },
                ChildOf(parent),
            ))
            .id();
        if self.hero_flights {
            commands.entity(host).insert(HeroRegistry::new());
        }
        if let Some(initial) = self.routes.resolve(CUPERTINO_DEFAULT_ROUTE_NAME) {
            let root = initial.spawn_settled(commands, host, theme);
            let mut entry = initial.entry(root);
            if entry.name.is_none() {
                entry.name = Some(CUPERTINO_DEFAULT_ROUTE_NAME.to_owned());
            }
            commands.entity(host).insert(CupertinoNavigatorState {
                entries: vec![entry],
                restoration_scope_id: self.restoration_scope_id.clone(),
                active: true,
            });
        }
        host
    }
}

// ── World helpers (run inside commands.queue closures) ───────────────────────

/// Seconds of a route kind's transition duration.
fn kind_duration_secs(kind: CupertinoRouteKind) -> f32 {
    crate::u32_to_f32(kind.transition_duration_ms()) / 1000.0
}

/// Queues hero flights for `tags` on the host's registry, if it has
/// one (see [`CupertinoNavigator::hero_flights`]).
fn queue_hero_flights(
    world: &mut World,
    navigator: Entity,
    tags: &[HeroTag],
    kind: CupertinoRouteKind,
    direction: HeroFlightDirection,
) {
    if tags.is_empty() {
        return;
    }
    let Some(mut registry) = world.get_mut::<HeroRegistry>(navigator) else {
        return;
    };
    let duration = kind_duration_secs(kind);
    for tag in tags {
        if matches!(direction, HeroFlightDirection::Push) {
            let _ = registry.start_flight(tag.clone(), duration, EasingCurve::FastOutSlowIn, None);
        } else {
            let _ = registry.start_reverse_flight(
                tag.clone(),
                duration,
                EasingCurve::FastOutSlowIn,
                None,
            );
        }
    }
}

/// Starts the exit animation of `entry`'s route (page transition
/// dismiss, dialog fade-out, or action-sheet slide-down — whichever
/// the route carries) and marks it popping for the cleanup system.
/// With `already_dismissed`, only the popping mark is applied (the
/// barrier-dismiss path already settled the instance).
fn dismiss_route_in_world(world: &mut World, entry: &CupertinoRouteEntry, already_dismissed: bool) {
    if !already_dismissed {
        if let Some(mut transition) = world.get_mut::<CupertinoPageTransition>(entry.route) {
            transition.dismiss();
        }
        // Modal states may live on an ancestor of the route entry:
        // `CupertinoAlertDialog::spawn` returns the dialog surface
        // while its state sits on the overlay root above it (the
        // action sheet returns its root, whose state is on itself).
        let mut cursor = entry.route;
        for _ in 0..3 {
            if let Some(mut dialog) = world.get_mut::<CupertinoAlertDialogState>(cursor) {
                dialog.dismiss();
                break;
            }
            if let Some(mut sheet) = world.get_mut::<CupertinoActionSheetState>(cursor) {
                sheet.dismiss();
                break;
            }
            let Some(parent) = world.get::<ChildOf>(cursor).map(ChildOf::parent) else {
                break;
            };
            cursor = parent;
        }
    }
    if let Some(mut meta) = world.get_mut::<CupertinoRoute>(entry.route) {
        meta.popping = true;
    }
}

/// Reveals a route that becomes current again: page roots hidden by a
/// non-maintaining cover return to flex, and a root that is now first
/// loses its back-swipe (Flutter's `isFirst` gate).
fn reveal_route_in_world(world: &mut World, entry: &CupertinoRouteEntry, is_first: bool) {
    if entry.kind.is_page()
        && let Some(mut node) = world.get_mut::<Node>(entry.route)
        && node.display == Display::None
    {
        node.display = Display::Flex;
    }
    if is_first && let Some(mut transition) = world.get_mut::<CupertinoPageTransition>(entry.route)
    {
        transition.pop_gesture_enabled = false;
    }
}

/// Hides a covered page route whose state is not maintained
/// (`maintainState: false`): it leaves layout until revealed again.
fn hide_route_in_world(world: &mut World, entry: &CupertinoRouteEntry) {
    if entry.kind.is_page()
        && !entry.maintain_state
        && let Some(mut node) = world.get_mut::<Node>(entry.route)
    {
        node.display = Display::None;
    }
}

/// Whether a host-inserted foundation [`PopScope`] vetoes popping
/// `route` (Flutter's `PopScope(canPop: false)` guard).
fn pop_scope_vetoes(world: &World, route: Entity) -> bool {
    world
        .get::<PopScope>(route)
        .is_some_and(|scope| !scope.can_pop)
}

/// Pops the top route in-place; `force` skips both the root guard and
/// the pop-scope veto (Flutter `pop` vs `maybePop`). Returns whether
/// anything popped. Emits [`CupertinoRoutePopped`].
fn pop_top_in_world(world: &mut World, navigator: Entity, force: bool) -> bool {
    {
        let Some(state) = world.get::<CupertinoNavigatorState>(navigator) else {
            return false;
        };
        let Some(top) = state.current_route() else {
            return false;
        };
        if !force && (!state.can_pop() || pop_scope_vetoes(world, top)) {
            return false;
        }
    }
    let (popped, previous, previous_is_first) = {
        let Some(mut state) = world.get_mut::<CupertinoNavigatorState>(navigator) else {
            return false;
        };
        let Some(popped) = state.pop() else {
            return false;
        };
        let previous = state.current().cloned();
        let previous_is_first = state.depth() == 1;
        (popped, previous, previous_is_first)
    };
    dismiss_route_in_world(world, &popped, false);
    if let Some(previous) = &previous {
        reveal_route_in_world(world, previous, previous_is_first);
        let tags = CupertinoNavigatorState::shared_hero_tags_between(
            &popped.hero_tags,
            &previous.hero_tags,
        );
        queue_hero_flights(
            world,
            navigator,
            &tags,
            popped.kind,
            HeroFlightDirection::Pop,
        );
    }
    world.trigger(CupertinoRoutePopped {
        entity: navigator,
        previous: previous.as_ref().map(|entry| entry.route),
        route: popped.route,
        name: popped.name.clone(),
        kind: popped.kind,
    });
    true
}

/// Removes one specific route from the stack (top or covered),
/// dismissing it unless `already_dismissed`. Emits
/// [`CupertinoRoutePopped`] with the route below it as `previous`.
fn remove_route_in_world(
    world: &mut World,
    navigator: Entity,
    route: Entity,
    already_dismissed: bool,
) -> bool {
    let removed_info = {
        let Some(mut state) = world.get_mut::<CupertinoNavigatorState>(navigator) else {
            return false;
        };
        let Some(position) = state
            .entries()
            .iter()
            .position(|entry| entry.route == route)
        else {
            return false;
        };
        let below = position
            .checked_sub(1)
            .and_then(|index| state.entry_at(index).cloned());
        let was_top = position + 1 == state.depth();
        let Some(removed) = state.remove(route) else {
            return false;
        };
        let new_top = state.current().cloned();
        let new_top_is_first = state.depth() == 1;
        (removed, below, was_top, new_top, new_top_is_first)
    };
    let (removed, below, was_top, new_top, new_top_is_first) = removed_info;
    dismiss_route_in_world(world, &removed, already_dismissed);
    if was_top && let Some(top) = &new_top {
        reveal_route_in_world(world, top, new_top_is_first);
        let tags =
            CupertinoNavigatorState::shared_hero_tags_between(&removed.hero_tags, &top.hero_tags);
        queue_hero_flights(
            world,
            navigator,
            &tags,
            removed.kind,
            HeroFlightDirection::Pop,
        );
    }
    world.trigger(CupertinoRoutePopped {
        entity: navigator,
        previous: below.as_ref().map(|entry| entry.route),
        route: removed.route,
        name: removed.name.clone(),
        kind: removed.kind,
    });
    true
}

/// Queues the stack bookkeeping of a just-spawned route: records the
/// entry, wires the page transition's outgoing page, hides a
/// non-maintaining cover, pairs hero flights, and emits
/// [`CupertinoRoutePushed`].
fn queue_push(commands: &mut Commands, navigator: Entity, entry: CupertinoRouteEntry) {
    commands.queue(move |world: &mut World| {
        let previous = {
            let Some(mut state) = world.get_mut::<CupertinoNavigatorState>(navigator) else {
                return;
            };
            let previous = state.current().cloned();
            state.push(entry.clone());
            previous
        };
        if let Some(previous) = &previous {
            hide_route_in_world(world, previous);
            let tags = CupertinoNavigatorState::shared_hero_tags_between(
                &previous.hero_tags,
                &entry.hero_tags,
            );
            queue_hero_flights(
                world,
                navigator,
                &tags,
                entry.kind,
                HeroFlightDirection::Push,
            );
        }
        if let Some(mut transition) = world.get_mut::<CupertinoPageTransition>(entry.route) {
            transition.outgoing = previous
                .as_ref()
                .filter(|prev| prev.kind.is_page())
                .map(|prev| prev.route);
            if previous.is_none() {
                transition.pop_gesture_enabled = false;
            }
        }
        world.trigger(CupertinoRoutePushed {
            entity: navigator,
            route: entry.route,
            previous: previous.as_ref().map(|prev| prev.route),
            name: entry.name.clone(),
            kind: entry.kind,
        });
    });
}

// ── Push/pop commands API ────────────────────────────────────────────────────

/// Pushes a page route onto `navigator` and returns its root.
///
/// The stack update, outgoing-page wiring, and
/// [`CupertinoRoutePushed`] emission apply when the queued commands
/// flush (the returned entity exists immediately, its stack record
/// lands with the flush — the usual Bevy commands contract).
#[must_use]
pub fn push_cupertino_page_route(
    commands: &mut Commands,
    navigator: Entity,
    route: CupertinoPageRoute,
    theme: &CupertinoThemeData,
) -> Entity {
    let root = route.spawn(commands, navigator, theme);
    queue_push(commands, navigator, route.entry(root));
    root
}

/// Pushes a dialog route onto `navigator` and returns its root
/// (Flutter: pushing [`CupertinoDialogRoute`] directly, the
/// restorable form behind `showCupertinoDialog`).
#[must_use]
pub fn push_cupertino_dialog_route(
    commands: &mut Commands,
    navigator: Entity,
    route: CupertinoDialogRoute,
    theme: &CupertinoThemeData,
) -> Entity {
    let root = route.spawn(commands, navigator, theme);
    queue_push(commands, navigator, route.entry(root));
    root
}

/// Pushes a modal popup route onto `navigator` and returns its root
/// (Flutter: pushing [`CupertinoModalPopupRoute`] directly,
/// the restorable form behind `showCupertinoModalPopup`).
#[must_use]
pub fn push_cupertino_modal_popup_route(
    commands: &mut Commands,
    navigator: Entity,
    route: CupertinoModalPopupRoute,
    theme: &CupertinoThemeData,
) -> Entity {
    let root = route.spawn(commands, navigator, theme);
    queue_push(commands, navigator, route.entry(root));
    root
}

/// Pushes the named route resolved by `routes` (the host reads its
/// [`CupertinoNavigatorRoutes`] component and passes it in); returns
/// the new route root, or `None` when no generator produced a route.
#[must_use]
pub fn push_named_cupertino_route(
    commands: &mut Commands,
    navigator: Entity,
    routes: &CupertinoNavigatorRoutes,
    name: &str,
    theme: &CupertinoThemeData,
) -> Option<Entity> {
    routes.push_named(commands, navigator, name, theme)
}

/// Re-pushes a restoration snapshot through the named table.
///
/// Into a fresh/empty navigator: the snapshot's bottom entry first.
/// Entries without a name, or whose name no longer resolves, are
/// skipped. Returns how many routes were pushed.
#[must_use]
pub fn restore_cupertino_routes(
    commands: &mut Commands,
    navigator: Entity,
    routes: &CupertinoNavigatorRoutes,
    theme: &CupertinoThemeData,
    snapshot: &[CupertinoRouteRestoration],
) -> usize {
    let mut pushed = 0;
    for entry in snapshot {
        if let Some(name) = &entry.name
            && routes
                .push_named(commands, navigator, name, theme)
                .is_some()
        {
            pushed += 1;
        }
    }
    pushed
}

/// Replaces the top route with a new page route.
///
/// Flutter's `Navigator.pushReplacement`: returns the new root; the
/// old top starts its exit and is despawned by the pop cleanup once
/// settled, and [`CupertinoRouteReplaced`] reports the swap.
#[must_use]
pub fn push_replacement_cupertino_page_route(
    commands: &mut Commands,
    navigator: Entity,
    route: CupertinoPageRoute,
    theme: &CupertinoThemeData,
) -> Entity {
    let root = route.spawn(commands, navigator, theme);
    let entry = route.entry(root);
    commands.queue(move |world: &mut World| {
        let replaced = {
            let Some(mut state) = world.get_mut::<CupertinoNavigatorState>(navigator) else {
                return;
            };
            state.push_replacement(entry.clone())
        };
        let below = {
            let Some(state) = world.get::<CupertinoNavigatorState>(navigator) else {
                return;
            };
            state.previous().cloned()
        };
        if let Some(below) = &below {
            hide_route_in_world(world, below);
        }
        if let Some(replaced) = &replaced {
            dismiss_route_in_world(world, replaced, false);
            let tags = CupertinoNavigatorState::shared_hero_tags_between(
                &replaced.hero_tags,
                &entry.hero_tags,
            );
            queue_hero_flights(
                world,
                navigator,
                &tags,
                entry.kind,
                HeroFlightDirection::Push,
            );
        }
        if let Some(mut transition) = world.get_mut::<CupertinoPageTransition>(entry.route) {
            transition.outgoing = below
                .as_ref()
                .filter(|prev| prev.kind.is_page())
                .map(|prev| prev.route);
            if below.is_none() {
                transition.pop_gesture_enabled = false;
            }
        }
        world.trigger(CupertinoRouteReplaced {
            entity: navigator,
            old_route: replaced
                .as_ref()
                .map_or(Entity::PLACEHOLDER, |old| old.route),
            new_route: entry.route,
            name: entry.name.clone(),
            kind: entry.kind,
        });
    });
    root
}

/// Pops the top route unconditionally (an empty stack is a no-op;
/// the exit animation runs and the root despawns via the pop
/// cleanup). The outcome is reported through
/// [`CupertinoRoutePopped`].
pub fn pop_cupertino_route(commands: &mut Commands, navigator: Entity) {
    commands.queue(move |world: &mut World| {
        let _ = pop_top_in_world(world, navigator, true);
    });
}

/// Pops the top route only when it may pop (root guard plus a
/// host-inserted foundation [`PopScope`] veto; Flutter's
/// `Navigator.maybePop`).
pub fn maybe_pop_cupertino_route(commands: &mut Commands, navigator: Entity) {
    commands.queue(move |world: &mut World| {
        let _ = pop_top_in_world(world, navigator, false);
    });
}

/// Removes one specific route from `navigator`'s stack (Flutter's
/// `Navigator.removeRoute`), dismissing it in place.
pub fn remove_cupertino_route(commands: &mut Commands, navigator: Entity, route: Entity) {
    commands.queue(move |world: &mut World| {
        let _ = remove_route_in_world(world, navigator, route, false);
    });
}

/// Pops routes until the route named `name` is on top (the root
/// always stays; Flutter's `Navigator.popUntil`).
pub fn pop_until_named_cupertino_route(commands: &mut Commands, navigator: Entity, name: &str) {
    let name = name.to_owned();
    commands.queue(move |world: &mut World| {
        loop {
            let (depth, at_target) = {
                let Some(state) = world.get::<CupertinoNavigatorState>(navigator) else {
                    return;
                };
                (
                    state.depth(),
                    state.current().is_some_and(|entry| entry.is_named(&name)),
                )
            };
            if depth <= 1 || at_target {
                return;
            }
            if !pop_top_in_world(world, navigator, true) {
                return;
            }
        }
    });
}

// ── Pop cleanup ──────────────────────────────────────────────────────────────

/// Despawns route roots whose exit has settled.
///
/// A route marked `popping` by the pop helpers (or by the
/// barrier-dismiss observer path) despawns once its own driver
/// settles: page transitions at progress `0` and idle, dialog /
/// action-sheet springs settled-closed *and* already reported
/// through their dismissed event (so the event always precedes the
/// despawn), and route roots carrying none of those drivers
/// immediately. Registered by `CupertinoNavigationPlugin` after the
/// page-transition step.
pub fn cleanup_popped_cupertino_routes_system(
    mut commands: Commands,
    routes: Query<(Entity, &CupertinoRoute)>,
    transitions: Query<&CupertinoPageTransition>,
    dialogs: Query<&CupertinoAlertDialogState>,
    sheets: Query<&CupertinoActionSheetState>,
    parents: Query<&ChildOf>,
    navigator_hosts: Query<&CupertinoNavigatorMarker>,
) {
    let mut finished: Vec<Entity> = Vec::new();
    for (route, meta) in &routes {
        if !meta.is_popping() {
            continue;
        }
        let done = transitions.get(route).map_or_else(
            |_| {
                // Modal state may sit on an ancestor (dialog surface ->
                // overlay root); resolve it the same way dismiss does.
                let mut cursor = route;
                let mut modal_done: Option<bool> = None;
                for _ in 0..3 {
                    if let Ok(dialog) = dialogs.get(cursor) {
                        modal_done = Some(dialog.is_settled_closed() && dialog.dismissed_reported);
                        break;
                    }
                    if let Ok(sheet) = sheets.get(cursor) {
                        modal_done = Some(sheet.is_settled_closed() && sheet.dismissed_reported);
                        break;
                    }
                    let Ok(parent) = parents.get(cursor) else {
                        break;
                    };
                    cursor = parent.parent();
                }
                modal_done.unwrap_or(true)
            },
            |transition| {
                transition.progress() <= f32::EPSILON
                    && !transition.is_transitioning()
                    && !transition.is_dragging()
            },
        );
        if done {
            finished.push(route);
        }
    }
    for route in finished {
        // Dialog/modal roots sit under a barrier wrapper below the
        // navigator host; despawn the whole presenter (the child of
        // the host on the route's ancestor path), not just the root.
        let mut topmost = route;
        let mut current = route;
        let mut found_host = false;
        while let Ok(parent) = parents.get(current) {
            let parent = parent.parent();
            if navigator_hosts.get(parent).is_ok() {
                found_host = true;
                break;
            }
            topmost = parent;
            current = parent;
        }
        commands
            .entity(if found_host { topmost } else { route })
            .despawn();
    }
}

// ── Back / barrier-dismiss observers (registered by the plugin) ─────────────

/// Walks from `start` up to the nearest navigator host whose stack
/// contains a walked route, returning `(navigator, route)`. The
/// route is the stack entry on the walked path closest to the
/// navigator — dialog/modal roots sit under a barrier wrapper below
/// the host, so the direct child of the host is not always the route
/// root. The dialog case inverts the relationship (the stack entry
/// is the dialog *surface*, a descendant of the overlay its
/// dismissed event targets), so entries below a visited entity also
/// match. This is how deep content events find their route without
/// event propagation.
fn navigator_route_of(
    start: Entity,
    parents: &Query<&ChildOf>,
    states: &Query<&CupertinoNavigatorState>,
) -> Option<(Entity, Entity)> {
    let mut current = start;
    let mut visited: Vec<Entity> = Vec::new();
    loop {
        if let Ok(state) = states.get(current) {
            if let Some(route) = visited
                .iter()
                .rev()
                .find(|entity| state.contains_route(**entity))
            {
                return Some((current, *route));
            }
            // Descendant case: a stack entry below a visited entity
            // (dialog surface below its overlay root).
            for entry in state.entries() {
                let mut cursor = entry.route;
                for _ in 0..64 {
                    if visited.contains(&cursor) {
                        return Some((current, entry.route));
                    }
                    let Ok(parent) = parents.get(cursor) else {
                        break;
                    };
                    cursor = parent.parent();
                }
            }
            return None;
        }
        visited.push(current);
        current = parents.get(current).ok()?.parent();
    }
}

/// Observer: a committed back-swipe on a route inside a navigator
/// pops that route (active navigators only — Flutter's
/// `NavigatorPopHandler(enabled:)` per tab). Pages outside any
/// navigator keep the host-owns-the-pop contract.
fn on_navigator_back_swipe(
    swipe: On<CupertinoBackSwipe>,
    parents: Query<&ChildOf>,
    states: Query<&CupertinoNavigatorState>,
    mut commands: Commands,
) {
    let Some((navigator, route)) = navigator_route_of(swipe.entity, &parents, &states) else {
        return;
    };
    let Some(state) = states.get(navigator).ok() else {
        return;
    };
    if !state.is_active() || state.current_route() != Some(route) {
        return;
    }
    commands.queue(move |world: &mut World| {
        let _ = pop_top_in_world(world, navigator, false);
    });
}

/// Observer: the navigation-bar back/cancel button inside a route
/// pops it (Flutter's `Navigator.maybePop` in the bar's
/// `onPressed`, gated to the active navigator).
fn on_navigator_back_requested(
    back: On<CupertinoBackRequested>,
    parents: Query<&ChildOf>,
    states: Query<&CupertinoNavigatorState>,
    mut commands: Commands,
) {
    let Some((navigator, route)) = navigator_route_of(back.bar, &parents, &states) else {
        return;
    };
    let Some(state) = states.get(navigator).ok() else {
        return;
    };
    if !state.is_active() || state.current_route() != Some(route) {
        return;
    }
    commands.queue(move |world: &mut World| {
        let _ = pop_top_in_world(world, navigator, false);
    });
}

/// Observer: a contained dialog that settled its barrier-dismiss
/// exit leaves the navigator stack and is despawned by the pop
/// cleanup (its `dismissed_reported` flag is already set, so the
/// cleanup cannot race the event). Dialogs outside a navigator keep
/// the host-despawns contract.
fn on_navigator_dialog_dismissed(
    dismissed: On<CupertinoAlertDialogDismissed>,
    parents: Query<&ChildOf>,
    states: Query<&CupertinoNavigatorState>,
    mut commands: Commands,
) {
    let Some((navigator, route)) = navigator_route_of(dismissed.entity, &parents, &states) else {
        return;
    };
    commands.queue(move |world: &mut World| {
        let _ = remove_route_in_world(world, navigator, route, true);
    });
}

/// Observer: the action-sheet twin of
/// [`on_navigator_dialog_dismissed`].
fn on_navigator_action_sheet_dismissed(
    dismissed: On<CupertinoActionSheetDismissed>,
    parents: Query<&ChildOf>,
    states: Query<&CupertinoNavigatorState>,
    mut commands: Commands,
) {
    let Some((navigator, route)) = navigator_route_of(dismissed.entity, &parents, &states) else {
        return;
    };
    commands.queue(move |world: &mut World| {
        let _ = remove_route_in_world(world, navigator, route, true);
    });
}

/// Registers the navigator's global back/dismiss observers on `app`
/// (called once by `CupertinoNavigationPlugin`).
pub(super) fn register_cupertino_navigator_observers(app: &mut bevy::app::App) {
    app.add_observer(on_navigator_back_swipe)
        .add_observer(on_navigator_back_requested)
        .add_observer(on_navigator_dialog_dismissed)
        .add_observer(on_navigator_action_sheet_dismissed);
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "assertions on just-built fixture entities in regression tests"
)]
mod tests {
    use super::*;
    use bevy::app::App;
    use bevy::prelude::MinimalPlugins;

    fn navigator_test_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(crate::foundations::CupertinoFoundationsPlugin);
        app.add_plugins(super::super::CupertinoNavigationPlugin);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::ZERO,
        ));
        app
    }

    #[test]
    fn cleanup_popped_route_without_navigator_host_only_despawns_route() {
        let mut app = navigator_test_app();
        let ui_root = app.world_mut().spawn(Node::default()).id();
        let parent = app
            .world_mut()
            .spawn((Node::default(), ChildOf(ui_root)))
            .id();
        let mut meta = CupertinoRoute::new(CupertinoRouteKind::Page);
        meta.popping = true;
        let route_root = app.world_mut().spawn((meta, ChildOf(parent))).id();

        app.update();

        assert!(
            app.world().get::<CupertinoRoute>(route_root).is_none(),
            "popping route despawns"
        );
        assert!(
            app.world().get::<Node>(parent).is_some(),
            "non-navigator parent is preserved"
        );
        assert!(
            app.world().get::<Node>(ui_root).is_some(),
            "UI root is preserved"
        );
    }

    #[test]
    fn push_replacement_of_root_route_disables_pop_gesture() {
        let mut app = navigator_test_app();
        let theme = CupertinoThemeData::default();
        let host = app
            .world_mut()
            .spawn((CupertinoNavigatorMarker, Node::default()))
            .id();
        let old_route = app.world_mut().spawn((Node::default(), ChildOf(host))).id();
        let mut state = CupertinoNavigatorState::default();
        state.push(CupertinoRouteEntry::new(
            old_route,
            CupertinoRouteKind::Page,
        ));
        app.world_mut().entity_mut(host).insert(state);

        let new_route = {
            let mut commands = app.world_mut().commands();
            let root = push_replacement_cupertino_page_route(
                &mut commands,
                host,
                CupertinoPageRoute::new(),
                &theme,
            );
            app.world_mut().flush();
            root
        };
        app.update();

        let transition = app
            .world()
            .get::<CupertinoPageTransition>(new_route)
            .expect("new route transition");
        assert!(
            !transition.pop_gesture_enabled,
            "replacement root route has no back-swipe"
        );
        assert_eq!(
            app.world()
                .get::<CupertinoNavigatorState>(host)
                .expect("navigator state")
                .current_route(),
            Some(new_route),
            "replacement becomes the current route"
        );
    }
}
