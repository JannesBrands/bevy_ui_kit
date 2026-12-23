//! Imperative `showModalBottomSheet` route (WP-26-1/F36).
//!
//! Flutter's `showModalBottomSheet<T>` (`bottom_sheet.dart:1286-1333`)
//! pushes a `ModalBottomSheetRoute` whose `Future<T?>` completes
//! exactly once: with the value passed to `Navigator.pop` inside the
//! sheet builder, or `null` on barrier tap, Escape, drag-dismiss, or
//! a bare `pop()`.
//!
//! Bevy has no navigator or future, so the route composes — the same
//! contract as
//! [`show_dialog`](crate::components::containment::show_dialog) and
//! the picker routes: the wrapper forces the sheet into its modal
//! presentation (stock scrim + `Dialog`/`ModalDialog`, no route engine
//! of its own) and a completion callback receives exactly one outcome.
//!
//! Sheets carry no action row, so an in-sheet pop surfaces as
//! `Some(outcome)` only for action/programmatic dismissals (the
//! drag-handle activation and the `dismiss_sheet` helper); barrier,
//! Escape, back, and swipe dismissals complete with `None`,
//! mirroring Flutter's `null` result. The callback storage is
//! `take()`n on the first dismissal, so the route can never
//! complete twice.
//!
//! Route parameters ride the builder: `barrier_alpha`,
//! `barrier_label`, `anchor_point`, `dismissible`, `enable_drag`,
//! `scroll_controlled`, `use_safe_area`, and the Bevy-extension
//! `traversal_edge_behavior` (Flutter's `showModalBottomSheet` has no
//! such parameter, `bottom_sheet.dart:1286-1333`; the modal route
//! resolves Flutter's Navigator default `parentScope`,
//! `routes.dart:1120-1134`, `navigator.dart:1278,1606`).
//!
//! Content follows the sheet contract: a builder closure through
//! [`Md3BottomSheet::spawn_with_content`] (WP-27-3/F31,
//! [`show_modal_bottom_sheet_with_content`]), the `.content(entity)`
//! pre-spawned convenience, or `.title(...)`. Completion arrives
//! through the capture-less fn-pointer
//! ([`show_modal_bottom_sheet`]) or the typed outcome channel
//! ([`show_modal_bottom_sheet_with_outcome_channel`], WP-27-3/F36).

use super::bottom_sheet::Md3BottomSheet;
use crate::components::containment::{Md3RouteValueReceiver, attach_route_value_channel};
use crate::core::events::{DismissReason, Md3Dismissed};
use crate::foundations::theme::Md3Theme;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query};
use std::sync::mpsc::{Receiver, Sender, channel};

/// Outcome delivered to a [`show_modal_bottom_sheet`] completion
/// callback when the sheet was popped by an action or
/// programmatically.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3SheetRouteOutcome {
    /// Why the sheet was dismissed.
    pub reason: DismissReason,
}

/// Completion callback of [`show_modal_bottom_sheet`].
///
/// `Some(outcome)` when the sheet was popped by an action or
/// programmatically, `None` on barrier tap, Escape, back, or swipe
/// (Flutter's `Future<T?>` completing with `null`). Fires exactly
/// once.
pub type Md3SheetCompletion = fn(Option<Md3SheetRouteOutcome>);

/// Receiving end of a [`show_modal_bottom_sheet_with_outcome_channel`]
/// route: the typed, capture-capable counterpart of the capture-less
/// [`Md3SheetCompletion`] fn-pointer (WP-27-3/F36).
///
/// Poll with [`Self::try_take`]: the outer `None` means the route has
/// not completed yet, `Some(None)` is Flutter's `null` completion,
/// and `Some(Some(outcome))` carries the pop. The route sends
/// exactly once.
#[derive(Debug)]
pub struct Md3SheetOutcomeReceiver {
    inner: Receiver<Option<Md3SheetRouteOutcome>>,
}

impl Md3SheetOutcomeReceiver {
    /// Takes the route outcome if the route has completed (see the
    /// type docs for the three-way reading).
    pub fn try_take(&mut self) -> Option<Option<Md3SheetRouteOutcome>> {
        self.inner.try_recv().ok()
    }
}

/// Pending completion of a `show_modal_bottom_sheet` route on the
/// sheet surface; taken on the first dismissal so the callback fires
/// exactly once.
#[derive(Component, Debug)]
pub struct Md3SheetRoute {
    /// Completion callback, consumed by the first dismissal.
    pub on_complete: Option<Md3SheetCompletion>,
    /// Typed outcome channel (WP-27-3/F36), consumed by the first
    /// dismissal; wins over `on_complete` when both are set.
    pub outcome_sender: Option<Sender<Option<Md3SheetRouteOutcome>>>,
}

/// Completes the route exactly once on its first dismissal.
fn on_route_dismissed(dismissed: On<Md3Dismissed>, mut routes: Query<&mut Md3SheetRoute>) {
    let Ok(mut route) = routes.get_mut(dismissed.entity) else {
        return;
    };
    if route.on_complete.is_none() && route.outcome_sender.is_none() {
        return;
    }
    let outcome = match dismissed.reason {
        DismissReason::Action | DismissReason::Programmatic => Some(Md3SheetRouteOutcome {
            reason: dismissed.reason,
        }),
        _ => None,
    };
    // WP-27-3/F36: the typed channel wins over the fn-pointer; both
    // sinks are `take()`n, so the route still completes exactly once.
    if let Some(sender) = route.outcome_sender.take() {
        let _ = sender.send(outcome);
    } else if let Some(on_complete) = route.on_complete.take() {
        on_complete(outcome);
    }
}

/// Attaches the route completion contract to a spawned sheet surface.
fn attach_route_completions(commands: &mut Commands, entity: Entity, route: Md3SheetRoute) {
    commands
        .entity(entity)
        .insert(route)
        .observe(on_route_dismissed);
}

/// Shows a modal bottom-sheet route (WP-26-1/F36).
///
/// Mirrors Flutter's `showModalBottomSheet`
/// (`bottom_sheet.dart:1286-1333`): the given [`Md3BottomSheet`]
/// builder is forced into its modal presentation (the route's
/// `isDismissible`/`enableDrag` ride the builder setters) and
/// `on_complete` fires exactly once.
///
/// Returns the sheet surface entity (its route content sits under the
/// `DisplayFeatureSubScreen` wrapper inside the `Md3ModalScrim`
/// ancestor).
#[must_use]
pub fn show_modal_bottom_sheet(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    sheet: Md3BottomSheet,
    on_complete: Md3SheetCompletion,
) -> Entity {
    let mut sheet_slot = None;
    commands.entity(parent).with_children(|child| {
        // The route always presents modally, like Flutter's
        // `ModalBottomSheetRoute`.
        sheet_slot = Some(sheet.modal().spawn(child, theme));
    });
    let entity = sheet_slot.unwrap_or(Entity::PLACEHOLDER);
    attach_route_completions(
        commands,
        entity,
        Md3SheetRoute {
            on_complete: Some(on_complete),
            outcome_sender: None,
        },
    );
    entity
}

/// Shows a modal bottom-sheet route with a custom content closure
/// (WP-27-3/F31), mirroring Flutter's `showModalBottomSheet(builder:)`
/// where the builder produces the sheet's child subtree.
///
/// Identical contract to [`show_modal_bottom_sheet`]; the closure
/// additionally runs inside the surface through
/// [`Md3BottomSheet::spawn_with_content`] and receives the surface
/// entity.
#[must_use]
pub fn show_modal_bottom_sheet_with_content<F>(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    sheet: Md3BottomSheet,
    on_complete: Md3SheetCompletion,
    content: F,
) -> Entity
where
    F: FnOnce(&mut ChildSpawnerCommands<'_>, Entity),
{
    let mut sheet_slot = None;
    commands.entity(parent).with_children(|child| {
        sheet_slot = Some(sheet.modal().spawn_with_content(child, theme, content));
    });
    let entity = sheet_slot.unwrap_or(Entity::PLACEHOLDER);
    attach_route_completions(
        commands,
        entity,
        Md3SheetRoute {
            on_complete: Some(on_complete),
            outcome_sender: None,
        },
    );
    entity
}

/// Shows a modal bottom-sheet route whose completion outcome is
/// delivered through a typed channel (WP-27-3/F36) instead of the
/// capture-less [`Md3SheetCompletion`] fn-pointer.
///
/// Identical spawn contract to [`show_modal_bottom_sheet`]; the
/// returned [`Md3SheetOutcomeReceiver`] is the Bevy-native
/// `Future<T?>` handle. The completion still fires exactly once.
#[must_use]
pub fn show_modal_bottom_sheet_with_outcome_channel(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    sheet: Md3BottomSheet,
) -> (Entity, Md3SheetOutcomeReceiver) {
    let (sender, receiver) = channel();
    let mut sheet_slot = None;
    commands.entity(parent).with_children(|child| {
        sheet_slot = Some(sheet.modal().spawn(child, theme));
    });
    let entity = sheet_slot.unwrap_or(Entity::PLACEHOLDER);
    attach_route_completions(
        commands,
        entity,
        Md3SheetRoute {
            on_complete: None,
            outcome_sender: Some(sender),
        },
    );
    (entity, Md3SheetOutcomeReceiver { inner: receiver })
}

/// Shows a modal bottom-sheet route with a content closure and a
/// typed outcome channel (WP-27-3/F31+F36).
///
/// Combines the [`show_modal_bottom_sheet_with_content`] spawn with
/// the [`show_modal_bottom_sheet_with_outcome_channel`] completion
/// contract.
#[must_use]
pub fn show_modal_bottom_sheet_with_outcome_and_content<F>(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    sheet: Md3BottomSheet,
    content: F,
) -> (Entity, Md3SheetOutcomeReceiver)
where
    F: FnOnce(&mut ChildSpawnerCommands<'_>, Entity),
{
    let (sender, receiver) = channel();
    let mut sheet_slot = None;
    commands.entity(parent).with_children(|child| {
        sheet_slot = Some(sheet.modal().spawn_with_content(child, theme, content));
    });
    let entity = sheet_slot.unwrap_or(Entity::PLACEHOLDER);
    attach_route_completions(
        commands,
        entity,
        Md3SheetRoute {
            on_complete: None,
            outcome_sender: Some(sender),
        },
    );
    (entity, Md3SheetOutcomeReceiver { inner: receiver })
}

/// Shows a modal bottom-sheet route whose outcome is an arbitrary typed
/// pop value `T` (Flutter `showModalBottomSheet<T>` with
/// `Navigator.pop(value)`, `bottom_sheet.dart:1286-1333`; WP-28-2/F36).
///
/// The route spawns like [`show_modal_bottom_sheet`] and returns a typed
/// [`Md3RouteValueReceiver<T>`] polled with
/// [`Md3RouteValueReceiver::try_take`]:
///
/// - `Some(Some(value))` after
///   [`pop_route_with_value`](crate::components::containment::pop_route_with_value)
///   (or a
///   [`Md3RouteValuePopped`](crate::components::containment::Md3RouteValuePopped)
///   event followed by [`Md3Dismissed`] carrying `T`),
/// - `Some(None)` on a value-less dismissal (barrier, Escape,
///   drag-dismiss, or bare dismissal),
/// - `None` while pending.
///
/// The channel fires exactly once.
#[must_use]
pub fn show_modal_bottom_sheet_with_value<T: Send + Sync + 'static>(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    sheet: Md3BottomSheet,
) -> (Entity, Md3RouteValueReceiver<T>) {
    let mut sheet_slot = None;
    commands.entity(parent).with_children(|child| {
        sheet_slot = Some(sheet.modal().spawn(child, theme));
    });
    let entity = sheet_slot.unwrap_or(Entity::PLACEHOLDER);
    let receiver = attach_route_value_channel::<T>(commands, entity);
    (entity, receiver)
}

/// Shows a modal bottom-sheet route with a custom content closure and a
/// typed pop-value outcome `T` (WP-28-2/F36).
///
/// The [`show_modal_bottom_sheet_with_content`] spawn paired with the
/// [`show_modal_bottom_sheet_with_value`] completion contract.
#[must_use]
pub fn show_modal_bottom_sheet_with_value_and_content<T: Send + Sync + 'static, F>(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    sheet: Md3BottomSheet,
    content: F,
) -> (Entity, Md3RouteValueReceiver<T>)
where
    F: FnOnce(&mut ChildSpawnerCommands<'_>, Entity),
{
    let mut sheet_slot = None;
    commands.entity(parent).with_children(|child| {
        sheet_slot = Some(sheet.modal().spawn_with_content(child, theme, content));
    });
    let entity = sheet_slot.unwrap_or(Entity::PLACEHOLDER);
    let receiver = attach_route_value_channel::<T>(commands, entity);
    (entity, receiver)
}
