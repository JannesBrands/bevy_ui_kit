//! Programmatic scroll control and restoration.
//!
//! Mirrors Flutter's `ScrollController` and `PageStorage` restoration,
//! simplified for the ECS (found-scroll-sliver WP-6/F-04/F-15, SCROLL-08
//! bucket keys, and the status-bar-tap scroll-to-top from
//! cupertino-components WP-16/C58/F8).
//!
//! There is no controller object holding a `World`: a [`ScrollHandle`] is a
//! copyable entity reference, [`ScrollTo`] messages carry the request, and
//! [`super::sync::sync_scroll_views_system`] consumes them through
//! [`super::state::ScrollViewState::jump_to`] /
//! [`super::state::ScrollViewState::animate_to`].
//!
//! Multi-view controllers (Flutter `ScrollController` attached to several
//! positions, `widgets/scroll_controller.dart:72-266`; SCROLL-08/WP-4) ride on
//! [`ScrollControllerRegistry`]: a [`ScrollControllerHandle`] names a
//! controller id, views attach with `ScrollView::controller(id)` (the spawned
//! [`ScrollControllerMembership`] component), and [`ScrollToController`] /
//! [`ScrollToPage`] messages fan out to every registered client before the
//! sync pass runs.
//!
//! [`PrimaryScrollController`] is the app-wide primary fallback target
//! (Flutter's `PrimaryScrollController` inheritance,
//! `widgets/primary_scroll_controller.dart`); hosts keep the handle of the
//! view they built, mark the status-bar-tap primary view with
//! [`PrimaryScrollView`] for [`scroll_to_top_system`] (Flutter's
//! `PrimaryScrollController` scoped to one view entity), and may additionally
//! point the [`PrimaryScrollController`] resource at a controller id or a
//! single entity for fallback consumers (keyboard scrolling).
//!
//! Since WP-24-8 a pane ancestor may instead host a
//! [`PrimaryScrollControllerComponent`] — Flutter's nearest-ancestor
//! `PrimaryScrollController.maybeOf(context)` resolution
//! (`widgets/primary_scroll_controller.dart:145-152`) — which shadows the
//! app-wide resource for descendants below it.

use super::page_snap::PageSnap;
use super::physics::ScrollAxis;
use super::state::ScrollViewState;
use crate::motion::EasingCurve;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::message::{Message, MessageReader, MessageWriter};
use bevy::ecs::query::With;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, ResMut};
use bevy::math::Vec2;
use std::collections::HashMap;
use std::fmt::Display;
use std::sync::Arc;

/// Copyable reference to a scroll view for programmatic control
/// (Flutter `ScrollController`'s attachable half, F-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScrollHandle {
    /// The scroll view entity this handle drives.
    pub entity: Entity,
}

impl ScrollHandle {
    /// Creates a handle for `entity` (usually the entity returned by
    /// `ScrollView::spawn_into`).
    #[must_use]
    pub const fn new(entity: Entity) -> Self {
        Self { entity }
    }

    /// The scroll view entity this handle drives.
    #[must_use]
    pub const fn entity(self) -> Entity {
        self.entity
    }
}

impl From<Entity> for ScrollHandle {
    fn from(entity: Entity) -> Self {
        Self { entity }
    }
}

/// Programmatic scroll request consumed by
/// [`super::sync::sync_scroll_views_system`] (Flutter
/// `ScrollController.jumpTo`/`animateTo`).
///
/// A `duration_secs` of `0.0` (or non-finite) jumps instantly; any other
/// duration animates through [`ScrollViewState::animate_to`] with `curve`.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct ScrollTo {
    /// The scroll view to move.
    pub entity: Entity,
    /// Target offset in logical pixels (unclamped, like
    /// [`ScrollViewState::jump_to`]/[`ScrollViewState::animate_to`]).
    pub target: Vec2,
    /// Animation duration in seconds; `0.0` jumps.
    pub duration_secs: f32,
    /// Easing curve for animated scrolls.
    pub curve: EasingCurve,
}

impl ScrollTo {
    /// An instant jump request for `entity` to `target`.
    #[must_use]
    pub const fn jump(entity: Entity, target: Vec2) -> Self {
        Self {
            entity,
            target,
            duration_secs: 0.0,
            curve: EasingCurve::Linear,
        }
    }

    /// An animated request for `entity` to reach `target` over
    /// `duration_secs` with `curve`.
    #[must_use]
    pub const fn animate(
        entity: Entity,
        target: Vec2,
        duration_secs: f32,
        curve: EasingCurve,
    ) -> Self {
        Self {
            entity,
            target,
            duration_secs,
            curve,
        }
    }
}

/// Queues an instant [`ScrollTo`] jump for `handle` (Flutter
/// `ScrollController.jumpTo`).
pub fn jump_scroll_to(writer: &mut MessageWriter<ScrollTo>, handle: ScrollHandle, target: Vec2) {
    writer.write(ScrollTo::jump(handle.entity, target));
}

/// Queues an animated [`ScrollTo`] for `handle` (Flutter
/// `ScrollController.animateTo`).
pub fn animate_scroll_to(
    writer: &mut MessageWriter<ScrollTo>,
    handle: ScrollHandle,
    target: Vec2,
    duration_secs: f32,
    curve: EasingCurve,
) {
    writer.write(ScrollTo::animate(
        handle.entity,
        target,
        duration_secs,
        curve,
    ));
}

/// Identity of a multi-view scroll controller (Flutter's
/// `ScrollController` object identity, `widgets/scroll_controller.dart:72`;
/// SCROLL-08/WP-4).
///
/// The id is a cheaply cloneable shared string (`Arc<str>` inside one
/// allocation made at construction).
///
/// Build it once from a `&str`/`String` via `From`/`From<&str>` or
/// [`ControllerId::new`], keep it on the [`ScrollControllerHandle`] you
/// drive, and pass the same id to every view that should move together
/// (`ScrollView::controller(id)`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct ControllerId(Arc<str>);

impl ControllerId {
    /// Creates an id from `id` (allocates once; clones are cheap).
    #[must_use]
    pub fn new(id: &str) -> Self {
        Self(Arc::from(id))
    }

    /// The id as a string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Length of the id in bytes.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether the id is the empty string.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Display for ControllerId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl From<&str> for ControllerId {
    fn from(id: &str) -> Self {
        Self::new(id)
    }
}

impl From<String> for ControllerId {
    fn from(id: String) -> Self {
        Self(Arc::from(id.into_boxed_str()))
    }
}

impl From<&String> for ControllerId {
    fn from(id: &String) -> Self {
        Self::new(id)
    }
}

impl From<Arc<str>> for ControllerId {
    fn from(id: Arc<str>) -> Self {
        Self(id)
    }
}

impl From<ScrollControllerHandle> for ControllerId {
    fn from(handle: ScrollControllerHandle) -> Self {
        handle.id
    }
}

impl From<&ScrollControllerHandle> for ControllerId {
    fn from(handle: &ScrollControllerHandle) -> Self {
        handle.id.clone()
    }
}

/// Registry of multi-view scroll controllers: controller id → attached
/// scroll-view entities (Flutter `ScrollController._positions`,
/// `widgets/scroll_controller.dart:151-164`; SCROLL-08/WP-4, S-24).
///
/// [`super::view::ScrollView::controller`] attachments (the
/// [`ScrollControllerMembership`] component) are reconciled into this
/// resource every frame by [`sync_scroll_controller_registry_system`].
/// Hosts may also register hand-built roots directly with [`Self::register`]
/// from their own systems.
///
/// Requests addressed to a controller with no clients are dropped silently
/// (ECS has no assert channel like Flutter's `hasClients` guard,
/// `widgets/scroll_controller.dart:158-164`) — query [`Self::has_clients`]
/// first when that matters.
///
/// Dead clients (despawned entities) are pruned when a request fans out to
/// them or their membership component is removed.
///
/// Registered by `UiFoundationPlugin`.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct ScrollControllerRegistry {
    clients: HashMap<ControllerId, Vec<Entity>>,
}

impl ScrollControllerRegistry {
    /// Creates an empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Attaches `entity` to controller `id` (idempotent: registering
    /// the same pair twice keeps one entry, order preserved).
    pub fn register(&mut self, id: impl Into<ControllerId>, entity: Entity) {
        let clients = self.clients.entry(id.into()).or_default();
        if !clients.contains(&entity) {
            clients.push(entity);
        }
    }

    /// Detaches `entity` from controller `id`, returning whether an
    /// entry was removed. Controllers left without clients are
    /// dropped from the registry.
    pub fn unregister(&mut self, id: &ControllerId, entity: Entity) -> bool {
        let Some(clients) = self.clients.get_mut(id) else {
            return false;
        };
        let before = clients.len();
        clients.retain(|client| *client != entity);
        let removed = clients.len() != before;
        if clients.is_empty() {
            self.clients.remove(id);
        }
        removed
    }

    /// Detaches `entity` from every controller, returning how many
    /// controllers it was removed from.
    pub fn remove_entity(&mut self, entity: Entity) -> usize {
        let mut removed = 0_usize;
        for clients in self.clients.values_mut() {
            let before = clients.len();
            clients.retain(|client| *client != entity);
            if clients.len() != before {
                removed += 1;
            }
        }
        self.clients.retain(|_, clients| !clients.is_empty());
        removed
    }

    /// Entities attached to controller `id`, in registration order
    /// (empty when the controller has no clients).
    #[must_use]
    pub fn clients(&self, id: &ControllerId) -> &[Entity] {
        match self.clients.get(id) {
            Some(clients) => clients,
            None => &[],
        }
    }

    /// Whether controller `id` has at least one attached client
    /// (Flutter `ScrollController.hasClients`,
    /// `widgets/scroll_controller.dart:158-164`).
    #[must_use]
    pub fn has_clients(&self, id: &ControllerId) -> bool {
        self.clients
            .get(id)
            .is_some_and(|clients| !clients.is_empty())
    }

    /// Whether `entity` is attached to controller `id`.
    #[must_use]
    pub fn is_registered(&self, id: &ControllerId, entity: Entity) -> bool {
        self.clients
            .get(id)
            .is_some_and(|clients| clients.contains(&entity))
    }

    /// Whether `entity` is attached to any controller other than `id`
    /// (allocation-free steady-state check for registry reconciliation).
    fn is_registered_elsewhere(&self, id: &ControllerId, entity: Entity) -> bool {
        self.clients
            .iter()
            .any(|(other, clients)| other != id && clients.contains(&entity))
    }

    /// Number of controllers with at least one client.
    #[must_use]
    pub fn controller_count(&self) -> usize {
        self.clients.len()
    }

    /// Total number of (controller, entity) attachments.
    #[must_use]
    pub fn total_clients(&self) -> usize {
        self.clients.values().map(Vec::len).sum()
    }

    /// Whether no controller has any client.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.clients.is_empty()
    }
}

/// Handle to a multi-view scroll controller (Flutter's
/// `ScrollController`, `widgets/scroll_controller.dart:72-266`;
/// SCROLL-08/WP-4).
///
/// Names a [`ControllerId`]; every view attached to that id (through
/// `ScrollView::controller(id)`) moves together when requests are
/// issued through this handle. The single-view [`ScrollHandle`] is
/// unchanged and remains the direct-entity fast path.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ScrollControllerHandle {
    /// The controller this handle drives.
    pub id: ControllerId,
}

impl ScrollControllerHandle {
    /// Creates a handle for controller `id`.
    pub fn new(id: impl Into<ControllerId>) -> Self {
        Self { id: id.into() }
    }

    /// The controller id this handle drives.
    #[must_use]
    pub const fn id(&self) -> &ControllerId {
        &self.id
    }

    /// Queues an instant [`ScrollToController`] jump for every
    /// attached view (Flutter `ScrollController.jumpTo` applied to
    /// all `_positions`, `widgets/scroll_controller.dart:239-244`).
    pub fn jump_to(&self, writer: &mut MessageWriter<ScrollToController>, target: Vec2) {
        writer.write(ScrollToController::jump(self.id.clone(), target));
    }

    /// Queues an animated [`ScrollToController`] for every attached
    /// view (Flutter `ScrollController.animateTo`,
    /// `widgets/scroll_controller.dart:219-225`).
    pub fn animate_to(
        &self,
        writer: &mut MessageWriter<ScrollToController>,
        target: Vec2,
        duration_secs: f32,
        curve: EasingCurve,
    ) {
        writer.write(ScrollToController::animate(
            self.id.clone(),
            target,
            duration_secs,
            curve,
        ));
    }

    /// Queues an instant [`ScrollToPage`] jump to `page` for every
    /// attached view that resolves pages (Flutter
    /// `PageController.jumpToPage`, `widgets/page_view.dart:227-241`).
    pub fn jump_to_page(&self, writer: &mut MessageWriter<ScrollToPage>, page: f32) {
        writer.write(ScrollToPage::jump(
            ScrollPageTarget::Controller(self.id.clone()),
            page,
        ));
    }

    /// Queues an animated [`ScrollToPage`] to `page` for every
    /// attached view that resolves pages (Flutter
    /// `PageController.animateToPage`, `widgets/page_view.dart:203-221`).
    pub fn animate_to_page(
        &self,
        writer: &mut MessageWriter<ScrollToPage>,
        page: f32,
        duration_secs: f32,
        curve: EasingCurve,
    ) {
        writer.write(ScrollToPage::animate(
            ScrollPageTarget::Controller(self.id.clone()),
            page,
            duration_secs,
            curve,
        ));
    }

    /// Queues an animated move to the page after each attached view's
    /// current (rounded) page (Flutter `PageController.nextPage`,
    /// `widgets/page_view.dart:248-250`).
    pub fn next_page(
        &self,
        writer: &mut MessageWriter<ScrollToPage>,
        duration_secs: f32,
        curve: EasingCurve,
    ) {
        writer.write(ScrollToPage::next(
            ScrollPageTarget::Controller(self.id.clone()),
            duration_secs,
            curve,
        ));
    }

    /// Queues an animated move to the page before each attached view's
    /// current (rounded) page (Flutter `PageController.previousPage`,
    /// `widgets/page_view.dart:257-259`).
    pub fn previous_page(
        &self,
        writer: &mut MessageWriter<ScrollToPage>,
        duration_secs: f32,
        curve: EasingCurve,
    ) {
        writer.write(ScrollToPage::previous(
            ScrollPageTarget::Controller(self.id.clone()),
            duration_secs,
            curve,
        ));
    }
}

impl From<&str> for ScrollControllerHandle {
    fn from(id: &str) -> Self {
        Self::new(id)
    }
}

impl From<String> for ScrollControllerHandle {
    fn from(id: String) -> Self {
        Self::new(id)
    }
}

impl From<ControllerId> for ScrollControllerHandle {
    fn from(id: ControllerId) -> Self {
        Self { id }
    }
}

/// Marks a scroll root as attached to the scroll controller `id`
/// (Flutter `ScrollController.attach`, `widgets/scroll_controller.dart:250-255`;
/// SCROLL-08/WP-4).
///
/// Inserted by `ScrollView::controller(id)` at spawn;
/// [`sync_scroll_controller_registry_system`] reconciles every marked
/// root into [`ScrollControllerRegistry`] (and drops the registration
/// when the component is removed or the entity despawns). Hosts
/// building roots by hand may insert it directly instead of calling
/// [`ScrollControllerRegistry::register`].
#[derive(Component, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ScrollControllerMembership {
    /// The controller this scroll root is attached to.
    pub id: ControllerId,
}

impl ScrollControllerMembership {
    /// Creates a membership marker for controller `id`.
    pub fn new(id: impl Into<ControllerId>) -> Self {
        Self { id: id.into() }
    }
}

impl From<ControllerId> for ScrollControllerMembership {
    fn from(id: ControllerId) -> Self {
        Self { id }
    }
}

impl From<&str> for ScrollControllerMembership {
    fn from(id: &str) -> Self {
        Self::new(id)
    }
}

/// Programmatic scroll request for every view attached to one
/// controller (Flutter `ScrollController.jumpTo`/`animateTo` fanned
/// out over `_positions`, `widgets/scroll_controller.dart:219-244`;
/// SCROLL-08/WP-4).
///
/// Consumed by [`scroll_to_controller_system`] ahead of
/// [`super::sync::sync_scroll_views_system`]. A `duration_secs` of
/// `0.0` (or non-finite) jumps instantly; any other duration animates
/// through [`ScrollViewState::animate_to`] with `curve`. Requests for
/// a controller without clients are dropped.
#[derive(Message, Debug, Clone, PartialEq)]
pub struct ScrollToController {
    /// The controller whose attached views move.
    pub id: ControllerId,
    /// Target offset in logical pixels (unclamped, like
    /// [`ScrollTo::target`]).
    pub target: Vec2,
    /// Animation duration in seconds; `0.0` jumps.
    pub duration_secs: f32,
    /// Easing curve for animated scrolls.
    pub curve: EasingCurve,
}

impl ScrollToController {
    /// An instant jump request for controller `id` to `target`.
    #[must_use]
    pub fn jump(id: impl Into<ControllerId>, target: Vec2) -> Self {
        Self {
            id: id.into(),
            target,
            duration_secs: 0.0,
            curve: EasingCurve::Linear,
        }
    }

    /// An animated request driving controller `id` to `target` over
    /// `duration_secs` with `curve`.
    #[must_use]
    pub fn animate(
        id: impl Into<ControllerId>,
        target: Vec2,
        duration_secs: f32,
        curve: EasingCurve,
    ) -> Self {
        Self {
            id: id.into(),
            target,
            duration_secs,
            curve,
        }
    }
}

/// Queues an instant [`ScrollToController`] jump for `handle`
/// (Flutter `ScrollController.jumpTo`).
pub fn jump_scroll_to_controller(
    writer: &mut MessageWriter<ScrollToController>,
    handle: &ScrollControllerHandle,
    target: Vec2,
) {
    handle.jump_to(writer, target);
}

/// Queues an animated [`ScrollToController`] for `handle` (Flutter
/// `ScrollController.animateTo`).
pub fn animate_scroll_to_controller(
    writer: &mut MessageWriter<ScrollToController>,
    handle: &ScrollControllerHandle,
    target: Vec2,
    duration_secs: f32,
    curve: EasingCurve,
) {
    handle.animate_to(writer, target, duration_secs, curve);
}

/// Applies one programmatic request to a view state: animated when
/// `duration_secs` is finite and positive, an instant jump otherwise
/// (the [`ScrollTo`] convention the sync pass already uses).
fn apply_programmatic_scroll(
    state: &mut ScrollViewState,
    target: Vec2,
    duration_secs: f32,
    curve: EasingCurve,
) {
    if duration_secs.is_finite() && duration_secs > 0.0 {
        state.animate_to(target, duration_secs, curve);
    } else {
        let _ = state.jump_to(target);
    }
}

/// Reconciles [`ScrollControllerMembership`] markers into
/// [`ScrollControllerRegistry`] (SCROLL-08/WP-4).
///
/// Marked roots are registered under their controller id, and roots
/// whose marker was removed (or that despawned) are detached from
/// every controller. The marker is authoritative for its root:
/// replacing it with another id detaches the root from the previous
/// controller (a position attaches to exactly one controller,
/// `widgets/scroll_controller.dart:250-255`), so manual
/// [`ScrollControllerRegistry::register`] calls on a marked root
/// under a different id do not survive reconciliation. Registered
/// by `UiFoundationPlugin` ahead of the controller/page request
/// consumers and the sync pass.
pub fn sync_scroll_controller_registry_system(
    registry: Option<ResMut<ScrollControllerRegistry>>,
    memberships: Query<(Entity, &ScrollControllerMembership)>,
    mut removed: RemovedComponents<ScrollControllerMembership>,
) {
    let Some(mut registry) = registry else {
        return;
    };
    for entity in removed.read() {
        registry.remove_entity(entity);
    }
    for (entity, membership) in &memberships {
        // The marker is the membership source of truth for its root:
        // replacing it with a different controller id (which may not
        // surface as a `RemovedComponents` event) must detach the
        // root from the previous controller, mirroring Flutter's
        // `ScrollPosition.detach` from the old controller on attach
        // to a new one (`widgets/scroll_controller.dart:250-255`).
        // In the steady state (registered under the marker id and
        // nowhere else) this only reads: no allocation, and the
        // registry is not marked as changed.
        let registered = registry.is_registered(&membership.id, entity);
        let elsewhere = registry.is_registered_elsewhere(&membership.id, entity);
        if registered && !elsewhere {
            continue;
        }
        if elsewhere {
            let stale: Vec<ControllerId> = registry
                .clients
                .iter()
                .filter(|(id, clients)| *id != &membership.id && clients.contains(&entity))
                .map(|(id, _)| id.clone())
                .collect();
            for old_id in stale {
                registry.unregister(&old_id, entity);
            }
        }
        registry.register(membership.id.clone(), entity);
    }
}

/// Consumes [`ScrollToController`] requests (SCROLL-08/WP-4).
///
/// Every entity registered under the request's controller id
/// jumps/animates to the target; dead clients are pruned from the
/// registry. Registered by `UiFoundationPlugin` ahead of
/// [`super::sync::sync_scroll_views_system`].
pub fn scroll_to_controller_system(
    mut requests: MessageReader<ScrollToController>,
    mut registry: Option<ResMut<ScrollControllerRegistry>>,
    mut views: Query<&mut ScrollViewState>,
) {
    let pending: Vec<ScrollToController> = requests.read().cloned().collect();
    for request in &pending {
        let clients: Vec<Entity> = registry
            .as_deref()
            .map_or_else(Vec::new, |registry| registry.clients(&request.id).to_vec());
        let mut dead = Vec::new();
        for entity in clients {
            match views.get_mut(entity) {
                Ok(mut state) => apply_programmatic_scroll(
                    &mut state,
                    request.target,
                    request.duration_secs,
                    request.curve,
                ),
                Err(_) => dead.push(entity),
            }
        }
        if !dead.is_empty()
            && let Some(registry) = registry.as_deref_mut()
        {
            for entity in dead {
                registry.unregister(&request.id, entity);
            }
        }
    }
}

/// What a [`ScrollToPage`] request addresses: one view entity or
/// every view attached to a controller (SCROLL-12/FEHL-04/WP-4).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ScrollPageTarget {
    /// A single scroll view entity (a [`ScrollHandle`]'s entity).
    Entity(Entity),
    /// Every view attached to this controller.
    Controller(ControllerId),
}

impl ScrollPageTarget {
    /// Addresses one scroll view `entity`.
    #[must_use]
    pub const fn entity(entity: Entity) -> Self {
        Self::Entity(entity)
    }

    /// Addresses every view attached to controller `id`.
    pub fn controller(id: impl Into<ControllerId>) -> Self {
        Self::Controller(id.into())
    }
}

impl From<Entity> for ScrollPageTarget {
    fn from(entity: Entity) -> Self {
        Self::Entity(entity)
    }
}

impl From<ScrollHandle> for ScrollPageTarget {
    fn from(handle: ScrollHandle) -> Self {
        Self::Entity(handle.entity)
    }
}

impl From<ControllerId> for ScrollPageTarget {
    fn from(id: ControllerId) -> Self {
        Self::Controller(id)
    }
}

impl From<ScrollControllerHandle> for ScrollPageTarget {
    fn from(handle: ScrollControllerHandle) -> Self {
        Self::Controller(handle.id)
    }
}

impl From<&ScrollControllerHandle> for ScrollPageTarget {
    fn from(handle: &ScrollControllerHandle) -> Self {
        Self::Controller(handle.id.clone())
    }
}

/// Page goal of a [`ScrollToPage`] request (SCROLL-12/FEHL-04/WP-4).
///
/// An explicit page, or the page after/before the view's current
/// (rounded) page — Flutter's `PageController.jumpToPage`/
/// `animateToPage`/`nextPage`/`previousPage`
/// (`widgets/page_view.dart:198-259`). The relative forms resolve
/// against the live state in [`scroll_to_page_system`], so senders
/// need no page bookkeeping of their own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScrollPageRequest {
    /// Jump/animate to this (fractional) page.
    Page(f32),
    /// Move to the page after the current rounded page
    /// (`page.round() + 1`, `widgets/page_view.dart:248-250`).
    Next,
    /// Move to the page before the current rounded page
    /// (`page.round() - 1`, `widgets/page_view.dart:257-259`).
    Previous,
}

impl ScrollPageRequest {
    /// An explicit-page goal.
    #[must_use]
    pub const fn page(page: f32) -> Self {
        Self::Page(page)
    }

    /// The next-page goal.
    #[must_use]
    pub const fn next_page() -> Self {
        Self::Next
    }

    /// The previous-page goal.
    #[must_use]
    pub const fn previous_page() -> Self {
        Self::Previous
    }
}

/// Programmatic page request for one view or every view of a
/// controller (Flutter `PageController` page API,
/// `widgets/page_view.dart:198-259`; SCROLL-12/FEHL-04/WP-4).
///
/// Consumed by [`scroll_to_page_system`] ahead of
/// [`super::sync::sync_scroll_views_system`]: the page resolves through
/// the view's [`PageSnap`] (`getPixelsFromPage`,
/// `widgets/page_view.dart:412-414`) once the viewport extent is measured;
/// a page addressed before measurement becomes the snap's pending initial
/// page (Flutter's `_pageToUseOnStartup`, `widgets/page_view.dart:211-214`).
///
/// Views without a [`PageSnap`] fall back to a viewport-sized page
/// (fraction `1.0`, the `PageController` default).
///
/// A `duration_secs` of `0.0` (or non-finite) jumps; any other duration
/// animates.
#[derive(Message, Debug, Clone, PartialEq)]
pub struct ScrollToPage {
    /// The view(s) to move.
    pub target: ScrollPageTarget,
    /// Which page to move to.
    pub request: ScrollPageRequest,
    /// Animation duration in seconds; `0.0` jumps.
    pub duration_secs: f32,
    /// Easing curve for animated scrolls.
    pub curve: EasingCurve,
}

impl ScrollToPage {
    /// An instant jump of `target` to `page`
    /// (`PageController.jumpToPage`, `widgets/page_view.dart:227-241`).
    #[must_use]
    pub fn jump(target: impl Into<ScrollPageTarget>, page: f32) -> Self {
        Self {
            target: target.into(),
            request: ScrollPageRequest::Page(page),
            duration_secs: 0.0,
            curve: EasingCurve::Linear,
        }
    }

    /// An animated move of `target` to `page` over `duration_secs`
    /// with `curve` (`PageController.animateToPage`,
    /// `widgets/page_view.dart:203-221`).
    #[must_use]
    pub fn animate(
        target: impl Into<ScrollPageTarget>,
        page: f32,
        duration_secs: f32,
        curve: EasingCurve,
    ) -> Self {
        Self {
            target: target.into(),
            request: ScrollPageRequest::Page(page),
            duration_secs,
            curve,
        }
    }

    /// An animated move of `target` to its next page
    /// (`PageController.nextPage`, `widgets/page_view.dart:248-250`).
    #[must_use]
    pub fn next(
        target: impl Into<ScrollPageTarget>,
        duration_secs: f32,
        curve: EasingCurve,
    ) -> Self {
        Self {
            target: target.into(),
            request: ScrollPageRequest::Next,
            duration_secs,
            curve,
        }
    }

    /// An animated move of `target` to its previous page
    /// (`PageController.previousPage`,
    /// `widgets/page_view.dart:257-259`).
    #[must_use]
    pub fn previous(
        target: impl Into<ScrollPageTarget>,
        duration_secs: f32,
        curve: EasingCurve,
    ) -> Self {
        Self {
            target: target.into(),
            request: ScrollPageRequest::Previous,
            duration_secs,
            curve,
        }
    }
}

/// Queues an instant [`ScrollToPage`] jump of `target` to `page`
/// (Flutter `PageController.jumpToPage`).
pub fn jump_scroll_to_page(
    writer: &mut MessageWriter<ScrollToPage>,
    target: impl Into<ScrollPageTarget>,
    page: f32,
) {
    writer.write(ScrollToPage::jump(target, page));
}

/// Queues an animated [`ScrollToPage`] move of `target` to `page`
/// (Flutter `PageController.animateToPage`).
pub fn animate_scroll_to_page(
    writer: &mut MessageWriter<ScrollToPage>,
    target: impl Into<ScrollPageTarget>,
    page: f32,
    duration_secs: f32,
    curve: EasingCurve,
) {
    writer.write(ScrollToPage::animate(target, page, duration_secs, curve));
}

/// Queues an animated [`ScrollPageRequest::Next`] move of `target`
/// (Flutter `PageController.nextPage`).
pub fn next_scroll_page(
    writer: &mut MessageWriter<ScrollToPage>,
    target: impl Into<ScrollPageTarget>,
    duration_secs: f32,
    curve: EasingCurve,
) {
    writer.write(ScrollToPage::next(target, duration_secs, curve));
}

/// Queues an animated [`ScrollPageRequest::Previous`] move of `target`
/// (Flutter `PageController.previousPage`).
pub fn previous_scroll_page(
    writer: &mut MessageWriter<ScrollToPage>,
    target: impl Into<ScrollPageTarget>,
    duration_secs: f32,
    curve: EasingCurve,
) {
    writer.write(ScrollToPage::previous(target, duration_secs, curve));
}

impl ScrollHandle {
    /// Queues an instant [`ScrollToPage`] jump of this view to
    /// `page` (Flutter `PageController.jumpToPage`).
    pub fn jump_to_page(self, writer: &mut MessageWriter<ScrollToPage>, page: f32) {
        jump_scroll_to_page(writer, self, page);
    }

    /// Queues an animated [`ScrollToPage`] move of this view to
    /// `page` (Flutter `PageController.animateToPage`).
    pub fn animate_to_page(
        self,
        writer: &mut MessageWriter<ScrollToPage>,
        page: f32,
        duration_secs: f32,
        curve: EasingCurve,
    ) {
        animate_scroll_to_page(writer, self, page, duration_secs, curve);
    }

    /// Queues an animated move of this view to its next page
    /// (Flutter `PageController.nextPage`).
    pub fn next_page(
        self,
        writer: &mut MessageWriter<ScrollToPage>,
        duration_secs: f32,
        curve: EasingCurve,
    ) {
        next_scroll_page(writer, self, duration_secs, curve);
    }

    /// Queues an animated move of this view to its previous page
    /// (Flutter `PageController.previousPage`).
    pub fn previous_page(
        self,
        writer: &mut MessageWriter<ScrollToPage>,
        duration_secs: f32,
        curve: EasingCurve,
    ) {
        previous_scroll_page(writer, self, duration_secs, curve);
    }
}

/// Resolution of one [`ScrollPageRequest`] against a live view
/// (extracted from [`scroll_to_page_system`]).
enum PageResolution {
    /// Move the view to this offset now.
    Offset(Vec2),
    /// The viewport is unmeasured: park the page as the snap's
    /// pending initial page (`_pageToUseOnStartup`).
    PendingPage(f32),
}

/// Resolves `request` against `state`/`snap` (SCROLL-12/WP-4).
///
/// The main axis follows the view's axis (`Both` picks the axis with the
/// larger scroll range, mirroring the sync pass's page snap). The page comes
/// from [`PageSnap::page_for_offset`] when a snap policy is present and from
/// a viewport-sized page (fraction `1.0`) otherwise.
///
/// `None` when the goal cannot be resolved yet (non-finite page, relative
/// goal without a measured viewport).
fn resolve_page_request(
    state: &ScrollViewState,
    snap: Option<&PageSnap>,
    request: ScrollPageRequest,
) -> Option<PageResolution> {
    let max_offset = state.max_offset();
    let vertical = match state.axis {
        ScrollAxis::Vertical => true,
        ScrollAxis::Horizontal => false,
        ScrollAxis::Both => max_offset.y >= max_offset.x,
    };
    let (current_main, viewport_main, max_main) = if vertical {
        (state.offset.y, state.viewport_extent.y, max_offset.y)
    } else {
        (state.offset.x, state.viewport_extent.x, max_offset.x)
    };
    let viewport_measured = viewport_main.is_finite() && viewport_main > 0.0;
    // Current fractional page on the main axis: through the snap's
    // geometry when present, else against a viewport-sized page.
    let current_page = || -> Option<f32> {
        if !viewport_measured || !current_main.is_finite() {
            return None;
        }
        let page = snap.map_or_else(
            || current_main / viewport_main,
            |snap| snap.page_for_offset(current_main, viewport_main),
        );
        page.is_finite().then_some(page)
    };
    // Flutter resolves next/previous from the *rounded* current page
    // (`page!.round() ± 1`, `widgets/page_view.dart:248-259`).
    let page = match request {
        ScrollPageRequest::Page(page) if page.is_finite() => page,
        ScrollPageRequest::Page(_) => return None,
        ScrollPageRequest::Next => current_page()?.round() + 1.0,
        ScrollPageRequest::Previous => current_page()?.round() - 1.0,
    };
    let target_main = if let Some(snap) = snap {
        if viewport_measured && snap.resolved_page_extent(viewport_main) > 0.0 {
            snap.offset_for_page(page, viewport_main, max_main)
        } else {
            return Some(PageResolution::PendingPage(page));
        }
    } else {
        if !viewport_measured {
            return None;
        }
        (page * viewport_main).clamp(0.0, max_main.max(0.0))
    };
    let mut target = state.offset;
    if vertical {
        target.y = target_main;
    } else {
        target.x = target_main;
    }
    Some(PageResolution::Offset(target))
}

/// Consumes [`ScrollToPage`] requests (SCROLL-12/FEHL-04/WP-4).
///
/// Resolves each page through the addressed view's [`PageSnap`] and
/// its measured viewport, then jumps/animates. Controller targets
/// fan out to every registered client (dead clients are pruned);
/// pages addressed before the viewport measures become the snap's
/// pending initial page. Registered by `UiFoundationPlugin` ahead
/// of [`super::sync::sync_scroll_views_system`].
pub fn scroll_to_page_system(
    mut requests: MessageReader<ScrollToPage>,
    mut registry: Option<ResMut<ScrollControllerRegistry>>,
    mut views: Query<(Entity, &mut ScrollViewState, Option<&mut PageSnap>)>,
) {
    let pending: Vec<ScrollToPage> = requests.read().cloned().collect();
    for request in &pending {
        let (entities, controller_id) = match &request.target {
            ScrollPageTarget::Entity(entity) => (vec![*entity], None),
            ScrollPageTarget::Controller(id) => (
                registry
                    .as_deref()
                    .map_or_else(Vec::new, |registry| registry.clients(id).to_vec()),
                Some(id.clone()),
            ),
        };
        let mut dead = Vec::new();
        for entity in entities {
            let Ok((_, mut state, mut snap)) = views.get_mut(entity) else {
                dead.push(entity);
                continue;
            };
            match resolve_page_request(&state, snap.as_deref(), request.request) {
                Some(PageResolution::Offset(target)) => {
                    apply_programmatic_scroll(
                        &mut state,
                        target,
                        request.duration_secs,
                        request.curve,
                    );
                }
                Some(PageResolution::PendingPage(page)) => {
                    if let Some(snap) = snap.as_mut() {
                        snap.initial_page = Some(page);
                    }
                }
                None => {}
            }
        }
        if !dead.is_empty()
            && let (Some(id), Some(registry)) = (controller_id, registry.as_deref_mut())
        {
            for entity in dead {
                registry.unregister(&id, entity);
            }
        }
    }
}

/// Primary scroll controller fallback target (SCROLL-08/WP-4).
///
/// Flutter's `PrimaryScrollController` inheritance
/// (`widgets/primary_scroll_controller.dart`), reduced to one
/// target: the controller id or single entity fallback consumers
/// (keyboard scrolling without a focused scroll view — WP-5) should
/// drive when no more specific target exists.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PrimaryScrollTarget {
    /// A single scroll view entity.
    Entity(Entity),
    /// Every view attached to this controller.
    Controller(ControllerId),
}

impl PrimaryScrollTarget {
    /// Targets one scroll view `entity`.
    #[must_use]
    pub const fn entity(entity: Entity) -> Self {
        Self::Entity(entity)
    }

    /// Targets every view attached to controller `id`.
    pub fn controller(id: impl Into<ControllerId>) -> Self {
        Self::Controller(id.into())
    }
}

impl From<Entity> for PrimaryScrollTarget {
    fn from(entity: Entity) -> Self {
        Self::Entity(entity)
    }
}

impl From<ScrollHandle> for PrimaryScrollTarget {
    fn from(handle: ScrollHandle) -> Self {
        Self::Entity(handle.entity)
    }
}

impl From<ControllerId> for PrimaryScrollTarget {
    fn from(id: ControllerId) -> Self {
        Self::Controller(id)
    }
}

impl From<ScrollControllerHandle> for PrimaryScrollTarget {
    fn from(handle: ScrollControllerHandle) -> Self {
        Self::Controller(handle.id)
    }
}

impl From<&ScrollControllerHandle> for PrimaryScrollTarget {
    fn from(handle: &ScrollControllerHandle) -> Self {
        Self::Controller(handle.id.clone())
    }
}

/// App-wide primary scroll controller (Flutter's inherited
/// `PrimaryScrollController`, `widgets/primary_scroll_controller.dart`;
/// SCROLL-08/WP-4).
///
/// Hosts point it at a controller id ([`Self::controller`]) or a single
/// entity ([`Self::entity`]) and fallback consumers resolve it through
/// [`Self::entities`] (the keyboard system is the WP-5 consumer).
///
/// A subtree may instead host a [`PrimaryScrollControllerComponent`]
/// ancestor, which shadows this resource for its descendants (WP-24-8,
/// nearest-ancestor `maybeOf` resolution).
///
/// This is distinct from [`PrimaryScrollView`], the per-entity marker the
/// status-bar tap ([`ScrollToTop`]) scopes by hierarchy.
///
/// Registered (empty) by `UiFoundationPlugin`; `init_resource` never
/// overwrites a value the host inserted first.
#[derive(Resource, Debug, Clone, PartialEq, Eq, Default)]
pub struct PrimaryScrollController {
    target: Option<PrimaryScrollTarget>,
}

impl PrimaryScrollController {
    /// Creates an empty primary controller (no fallback target).
    #[must_use]
    pub const fn new() -> Self {
        Self { target: None }
    }

    /// Creates a primary controller targeting one `entity`.
    #[must_use]
    pub const fn entity(entity: Entity) -> Self {
        Self {
            target: Some(PrimaryScrollTarget::Entity(entity)),
        }
    }

    /// Creates a primary controller targeting controller `id`.
    pub fn controller(id: impl Into<ControllerId>) -> Self {
        Self {
            target: Some(PrimaryScrollTarget::Controller(id.into())),
        }
    }

    /// The current fallback target, if any.
    #[must_use]
    pub const fn target(&self) -> Option<&PrimaryScrollTarget> {
        self.target.as_ref()
    }

    /// Whether a fallback target is set.
    #[must_use]
    pub const fn is_set(&self) -> bool {
        self.target.is_some()
    }

    /// Replaces the fallback target (`None` clears it).
    pub fn set_target(&mut self, target: Option<PrimaryScrollTarget>) {
        self.target = target;
    }

    /// Points the fallback at one `entity`.
    pub fn set_entity(&mut self, entity: Entity) {
        self.target = Some(PrimaryScrollTarget::Entity(entity));
    }

    /// Points the fallback at controller `id`.
    pub fn set_controller(&mut self, id: impl Into<ControllerId>) {
        self.target = Some(PrimaryScrollTarget::Controller(id.into()));
    }

    /// Clears the fallback target.
    pub fn clear(&mut self) {
        self.target = None;
    }

    /// Resolves the fallback target to entities: the single entity,
    /// every client of the controller (through `registry`), or an
    /// empty vec when unset / the controller has no clients.
    #[must_use]
    pub fn entities(&self, registry: Option<&ScrollControllerRegistry>) -> Vec<Entity> {
        match &self.target {
            Some(PrimaryScrollTarget::Entity(entity)) => vec![*entity],
            Some(PrimaryScrollTarget::Controller(id)) => {
                registry.map_or_else(Vec::new, |registry| registry.clients(id).to_vec())
            }
            None => Vec::new(),
        }
    }
}

/// Maximum ancestors [`nearest_primary_scroll_controller`] walks
/// (malformed guard), matching `MAX_SCROLL_BEHAVIOR_DEPTH`.
pub const MAX_PRIMARY_SCROLL_CONTROLLER_DEPTH: usize = 64;

/// The per-entity component form of [`PrimaryScrollController`]
/// (WP-24-8/SCROLL-04).
///
/// Hosted by a pane ancestor so fallback consumers below it resolve
/// this primary instead of the app-wide resource (Flutter's
/// `PrimaryScrollController` inherited widget,
/// `widgets/primary_scroll_controller.dart:57-83`).
///
/// The wrapper exists because Bevy 0.20 enforces singletons for
/// `derive(Resource)` types (see the `MediaQueryData` docs in
/// `crate::media_query`): the resource singleton and the per-entity values
/// must be distinct types.
///
/// [`nearest_primary_scroll_controller`] unwraps this component, so
/// consumers read plain [`PrimaryScrollController`] values either way.
///
/// Like Flutter's widget, presence alone carries the association — an empty
/// primary (`PrimaryScrollController::new()`, the `.none` analogue) still
/// shadows outer ancestors and the resource.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct PrimaryScrollControllerComponent(pub PrimaryScrollController);

impl PrimaryScrollControllerComponent {
    /// Creates the component form of `primary`.
    #[must_use]
    pub const fn new(primary: PrimaryScrollController) -> Self {
        Self(primary)
    }

    /// Creates a component targeting one scroll view `entity`.
    #[must_use]
    pub const fn entity(entity: Entity) -> Self {
        Self(PrimaryScrollController::entity(entity))
    }

    /// Creates a component targeting controller `id`.
    pub fn controller(id: impl Into<ControllerId>) -> Self {
        Self(PrimaryScrollController::controller(id))
    }

    /// Returns the inner primary controller.
    #[must_use]
    pub fn into_inner(self) -> PrimaryScrollController {
        self.0
    }
}

impl std::ops::Deref for PrimaryScrollControllerComponent {
    type Target = PrimaryScrollController;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for PrimaryScrollControllerComponent {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl From<PrimaryScrollController> for PrimaryScrollControllerComponent {
    fn from(primary: PrimaryScrollController) -> Self {
        Self::new(primary)
    }
}

/// Finds the nearest [`PrimaryScrollController`] at or above `entity`.
///
/// The walk unwraps the [`PrimaryScrollControllerComponent`] an
/// ancestor hosts — the Bevy form of Flutter's
/// `PrimaryScrollController.maybeOf(context)`
/// (`widgets/primary_scroll_controller.dart:145-152`;
/// WP-24-8/SCROLL-04).
///
/// The walk starts at the entity itself and follows [`ChildOf`]
/// upwards for at most [`MAX_PRIMARY_SCROLL_CONTROLLER_DEPTH`] links;
/// `None` means no ancestor carries a component value and the caller
/// uses the app-wide [`PrimaryScrollController`] resource.
#[must_use]
pub fn nearest_primary_scroll_controller(
    entity: Entity,
    primaries: &Query<&PrimaryScrollControllerComponent>,
    parents: &Query<&ChildOf>,
) -> Option<PrimaryScrollController> {
    let mut current = Some(entity);
    for _ in 0..=MAX_PRIMARY_SCROLL_CONTROLLER_DEPTH {
        let node = current?;
        if let Ok(value) = primaries.get(node) {
            return Some(value.0.clone());
        }
        current = parents.get(node).ok().map(ChildOf::parent);
    }
    None
}

/// Marks a scroll root as the primary scroll view for
/// [`scroll_to_top_system`] (Flutter's primary scroll view,
/// `widgets/primary_scroll_controller.dart`; WP-16/C58/F8).
///
/// Attach it to the one scroll view a status-bar tap should scroll to
/// the top ([`super::view::ScrollView::primary`] does this at spawn).
/// Unmarked views never react to [`ScrollToTop`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PrimaryScrollView;

/// Duration of a status-bar-tap scroll-to-top animation in seconds
/// (Flutter eyeballed 500 ms from iOS,
/// `cupertino/page_scaffold.dart:129-133`).
pub const STATUS_BAR_TAP_DURATION_SECS: f32 = 0.5;

/// Scroll-to-top request consumed by [`scroll_to_top_system`].
///
/// Matches Flutter's status-bar tap (`CupertinoPageScaffold.handleStatusBarTap`
/// animates the primary scroll controller to `0.0` over 500 ms with
/// `Curves.linearToEaseOut`, `cupertino/page_scaffold.dart:114-134`).
///
/// `scope: None` animates every [`PrimaryScrollView`]; `scope: Some(s)`
/// animates only primary views at or below `s` in the hierarchy, which
/// is how a scaffold claims a tap for its own subtree (Flutter's
/// hit-testable-at-origin guard, `page_scaffold.dart:118-127`,
/// simplified: the host emits the tap on the foreground scaffold).
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScrollToTop {
    /// Subtree restricting the request, or `None` for every primary view.
    pub scope: Option<Entity>,
}

impl ScrollToTop {
    /// Animates every [`PrimaryScrollView`] to the top.
    #[must_use]
    pub const fn all() -> Self {
        Self { scope: None }
    }

    /// Animates only the primary views at or below `scope`.
    #[must_use]
    pub const fn scoped(scope: Entity) -> Self {
        Self { scope: Some(scope) }
    }
}

/// Maximum ancestors the scope walk in [`scroll_to_top_system`] follows
/// before giving up (malformed-hierarchy guard).
const MAX_SCROLL_TO_TOP_ANCESTORS: usize = 64;

/// Animates every in-scope [`PrimaryScrollView`] to its top.
///
/// The top is offset zero, or the legal minimum of a
/// nonzero-minimum view (WP-9), over
/// [`STATUS_BAR_TAP_DURATION_SECS`] with
/// [`EasingCurve::LinearToEaseOut`] (Flutter's status-bar tap,
/// `cupertino/page_scaffold.dart:129-133`).
///
/// Registered by `UiFoundationPlugin` ahead of
/// [`super::sync::sync_scroll_views_system`]; reduced motion snaps the
/// animation in the sync pass like every other `animate_to`.
pub fn scroll_to_top_system(
    mut taps: MessageReader<ScrollToTop>,
    parents: Query<&ChildOf>,
    mut views: Query<(Entity, &mut ScrollViewState), With<PrimaryScrollView>>,
) {
    // Collect the taps first: the view query is borrowed mutably below,
    // and a repeated tap in one frame simply re-targets the same
    // zero destination (the animation restarts from the current
    // offset, like Flutter's `animateTo`).
    let taps: Vec<ScrollToTop> = taps.read().copied().collect();
    if taps.is_empty() {
        return;
    }
    for (entity, mut state) in &mut views {
        let in_scope = taps.iter().any(|tap| {
            tap.scope
                .is_none_or(|scope| entity_is_at_or_below(entity, scope, &parents))
        });
        if in_scope {
            // The top of a nonzero-minimum view is its legal
            // minimum (WP-9); the cross axis keeps `0` (the
            // `animate_to` target was `Vec2::ZERO` there, and only
            // scroll axes carry a minimum).
            let min_offset = state.finite_min_offset();
            let target = Vec2::new(
                if state.axis.allows_horizontal() {
                    min_offset.x
                } else {
                    0.0
                },
                if state.axis.allows_vertical() {
                    min_offset.y
                } else {
                    0.0
                },
            );
            state.animate_to(
                target,
                STATUS_BAR_TAP_DURATION_SECS,
                EasingCurve::LinearToEaseOut,
            );
        }
    }
}

/// Whether `entity` is `scope` itself or a descendant of it (bounded
/// ancestor walk, malformed-hierarchy guard).
fn entity_is_at_or_below(entity: Entity, scope: Entity, parents: &Query<&ChildOf>) -> bool {
    let mut current = entity;
    for _ in 0..=MAX_SCROLL_TO_TOP_ANCESTORS {
        if current == scope {
            return true;
        }
        match parents.get(current) {
            Ok(child_of) => current = child_of.parent(),
            Err(_) => return false,
        }
    }
    false
}

/// Saved scroll offsets keyed by `(bucket, id)` (Flutter's restoration
/// bucket path plus restoration id,
/// `widgets/scroll_position.dart:500-546`; F-15, bucket-scoped by
/// WP-16/C58/F8 following SCROLL-08).
///
/// Written by the sync pass when a view's scrolling ends
/// ([`super::notifications::ScrollNotification::Ended`]) and read on the
/// first sync pass of a view spawned with the same
/// [`super::view::ScrollView::restoration_id`] and
/// [`super::view::ScrollView::restoration_bucket`].
///
/// The bucket-less accessors ([`Self::save`]/[`Self::saved_offset`]/
/// [`Self::remove`]) use the default bucket `""`, so ids saved before
/// buckets existed keep resolving (SCROLL-08: "Default-Bucket `""` →
/// bestehende Keys bleiben gültig").
///
/// Hosts may also seed or inspect buckets directly.
///
/// Registered by `UiFoundationPlugin`.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct ScrollRestorationStore {
    entries: HashMap<(String, String), Vec2>,
}

impl ScrollRestorationStore {
    /// Creates an empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Saves `offset` under `(bucket, id)`, replacing any previous
    /// entry in the same bucket; other buckets keep their own offset
    /// for the same `id` (the bucket-collision guard).
    pub fn save_bucketed(&mut self, bucket: &str, id: &str, offset: Vec2) {
        self.entries
            .insert((bucket.to_owned(), id.to_owned()), offset);
    }

    /// The saved offset for `(bucket, id)`, if one was written.
    #[must_use]
    pub fn saved_offset_bucketed(&self, bucket: &str, id: &str) -> Option<Vec2> {
        self.entries
            .get(&(bucket.to_owned(), id.to_owned()))
            .copied()
    }

    /// Drops the entry for `(bucket, id)`, returning the saved offset
    /// if present.
    pub fn remove_bucketed(&mut self, bucket: &str, id: &str) -> Option<Vec2> {
        self.entries.remove(&(bucket.to_owned(), id.to_owned()))
    }

    /// Drops every entry in `bucket`, returning how many were removed.
    pub fn clear_bucket(&mut self, bucket: &str) -> usize {
        let before = self.entries.len();
        self.entries
            .retain(|(entry_bucket, _), _| entry_bucket != bucket);
        before - self.entries.len()
    }

    /// Saves `offset` under `id` in the default bucket (`""`),
    /// replacing any previous entry.
    pub fn save(&mut self, id: &str, offset: Vec2) {
        self.save_bucketed("", id, offset);
    }

    /// The saved offset for `id` in the default bucket, if present.
    #[must_use]
    pub fn saved_offset(&self, id: &str) -> Option<Vec2> {
        self.saved_offset_bucketed("", id)
    }

    /// Drops the entry for `id` in the default bucket, returning the
    /// saved offset if present.
    pub fn remove(&mut self, id: &str) -> Option<Vec2> {
        self.remove_bucketed("", id)
    }

    /// Drops every saved offset.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Whether the store holds no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Number of saved offsets.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ControllerId, PrimaryScrollController, ScrollControllerRegistry, ScrollRestorationStore,
    };
    use bevy::ecs::entity::Entity;
    use bevy::ecs::world::World;
    use bevy::math::Vec2;

    fn spawned_entity(world: &mut World) -> Entity {
        world.spawn(()).id()
    }

    #[test]
    fn registry_registers_dedups_and_unregisters() {
        // SCROLL-08/WP-4: one controller id fans out to many entities
        // (`ScrollController._positions`,
        // `widgets/scroll_controller.dart:151-164`); registration is
        // idempotent and order-preserving, unregistration drops
        // emptied controllers.
        let mut registry = ScrollControllerRegistry::new();
        let main = ControllerId::new("main");
        let mut world = World::new();
        let (a, b) = (spawned_entity(&mut world), spawned_entity(&mut world));
        registry.register("main", a);
        registry.register(main.clone(), b);
        registry.register("main", a);
        assert_eq!(registry.clients(&main), [a, b]);
        assert!(registry.has_clients(&main));
        assert!(registry.is_registered(&main, a));
        assert_eq!(registry.controller_count(), 1);
        assert_eq!(registry.total_clients(), 2);

        registry.register("other", a);
        assert_eq!(registry.remove_entity(a), 2, "detached from both");
        assert_eq!(registry.clients(&main), [b]);
        assert!(!registry.has_clients(&ControllerId::new("other")));

        assert!(registry.unregister(&main, b));
        assert!(!registry.unregister(&main, b), "second removal is a no-op");
        assert!(registry.is_empty());
    }

    #[test]
    fn primary_controller_resolves_controller_and_entity() {
        // SCROLL-08/WP-4: the primary fallback resource resolves a
        // controller id through the registry and a bare entity
        // directly (WP-5 keyboard fallback consumer).
        let mut registry = ScrollControllerRegistry::new();
        let mut world = World::new();
        let (a, b) = (spawned_entity(&mut world), spawned_entity(&mut world));
        registry.register("main", a);
        registry.register("main", b);

        let mut primary = PrimaryScrollController::new();
        assert!(!primary.is_set());
        assert_eq!(primary.entities(Some(&registry)), Vec::<Entity>::new());

        primary.set_controller("main");
        assert!(primary.is_set());
        assert_eq!(primary.entities(Some(&registry)), [a, b]);
        assert_eq!(primary.entities(None), Vec::<Entity>::new());

        primary.set_entity(b);
        assert_eq!(primary.entities(Some(&registry)), [b]);

        primary.clear();
        assert!(!primary.is_set());
    }

    #[test]
    fn nearest_primary_component_shadows_outer_ancestors() {
        // WP-24-8: `PrimaryScrollController.maybeOf(context)`
        // (`widgets/primary_scroll_controller.dart:145-152`) — the
        // walk is self-inclusive and the nearest ancestor wins.
        use super::{PrimaryScrollControllerComponent, nearest_primary_scroll_controller};
        use bevy::ecs::hierarchy::ChildOf;
        use bevy::ecs::system::Query;
        use std::sync::{Arc, Mutex};

        let mut app = bevy::app::App::new();
        let world = app.world_mut();
        let (a, b) = (spawned_entity(world), spawned_entity(world));
        let outer = world
            .spawn(PrimaryScrollControllerComponent::entity(a))
            .id();
        let inner = world
            .spawn((PrimaryScrollControllerComponent::entity(b), ChildOf(outer)))
            .id();
        let child = world.spawn(ChildOf(inner)).id();
        let orphan = world.spawn_empty().id();
        let found: Arc<Mutex<Vec<Option<PrimaryScrollController>>>> =
            Arc::new(Mutex::new(Vec::new()));
        let found_in_system = Arc::clone(&found);
        app.add_systems(
            bevy::app::Update,
            move |primaries: Query<&PrimaryScrollControllerComponent>, parents: Query<&ChildOf>| {
                let mut found = found_in_system
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                found.push(nearest_primary_scroll_controller(
                    child, &primaries, &parents,
                ));
                found.push(nearest_primary_scroll_controller(
                    inner, &primaries, &parents,
                ));
                found.push(nearest_primary_scroll_controller(
                    orphan, &primaries, &parents,
                ));
            },
        );
        app.update();
        let found = found
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        assert_eq!(
            found[0],
            Some(PrimaryScrollController::entity(b)),
            "nearest (inner) ancestor wins"
        );
        assert_eq!(
            found[1],
            Some(PrimaryScrollController::entity(b)),
            "the walk includes the entity itself"
        );
        assert_eq!(found[2], None, "no ancestor component anywhere");
    }

    #[test]
    fn buckets_keep_same_id_offsets_apart() {
        // SCROLL-08/WP-16: two buckets may hold the same restoration
        // id with independent offsets (Flutter's bucket path scopes
        // the id, `widgets/scroll_position.dart:500-546`).
        let mut store = ScrollRestorationStore::new();
        store.save_bucketed("tab-a", "list", Vec2::new(0.0, 300.0));
        store.save_bucketed("tab-b", "list", Vec2::new(0.0, 600.0));
        assert_eq!(
            store.saved_offset_bucketed("tab-a", "list"),
            Some(Vec2::new(0.0, 300.0))
        );
        assert_eq!(
            store.saved_offset_bucketed("tab-b", "list"),
            Some(Vec2::new(0.0, 600.0))
        );

        // Re-saving one bucket leaves the other untouched.
        store.save_bucketed("tab-a", "list", Vec2::new(0.0, 353.0));
        assert_eq!(
            store.saved_offset_bucketed("tab-b", "list"),
            Some(Vec2::new(0.0, 600.0))
        );

        // Clearing one bucket drops only its entries.
        assert_eq!(store.clear_bucket("tab-a"), 1);
        assert_eq!(store.saved_offset_bucketed("tab-a", "list"), None);
        assert_eq!(
            store.saved_offset_bucketed("tab-b", "list"),
            Some(Vec2::new(0.0, 600.0))
        );
        assert_eq!(store.len(), 1);
    }

    #[test]
    fn default_bucket_keeps_legacy_ids_valid() {
        // SCROLL-08: the bucket-less accessors use bucket `""`, so
        // offsets saved before buckets existed still resolve, and a
        // bucketed save under `""` is the same entry.
        let mut store = ScrollRestorationStore::new();
        store.save("list", Vec2::new(0.0, 300.0));
        assert_eq!(
            store.saved_offset_bucketed("", "list"),
            Some(Vec2::new(0.0, 300.0))
        );
        store.save_bucketed("", "list", Vec2::new(0.0, 310.0));
        assert_eq!(store.saved_offset("list"), Some(Vec2::new(0.0, 310.0)));
        assert_eq!(store.remove("list"), Some(Vec2::new(0.0, 310.0)));
        assert!(store.is_empty());
    }
}
