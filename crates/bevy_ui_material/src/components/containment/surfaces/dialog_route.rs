//! Imperative `showDialog` route (WP-26-1/F36).
//!
//! Flutter's `showDialog<T>` (`dialog.dart:1621-1665`) pushes a
//! `DialogRoute` whose `Future<T?>` completes exactly once: with the
//! value passed to `Navigator.pop` from inside the dialog, or `null`
//! when the route is dismissed by the barrier, Escape, or back
//! without a value.
//!
//! Bevy has no navigator or future, so the route composes instead —
//! the same contract the picker routes (`show_date_picker` et al.)
//! already use: the wrapper spawns the modal [`Md3Dialog`] (scrim,
//! native `Dialog`/`ModalDialog`, focus trap, barrier/Escape gates,
//! fades — no route engine of its own) and a completion callback
//! receives exactly one outcome.
//!
//! The outcome carries the last activated dialog action
//! (`Md3DialogActionActivated` id + label) when an action closed the
//! dialog — the Bevy-native equivalent of the value a Flutter action
//! button pops with. It is `None` (Flutter's `null`) when the route is
//! dismissed without a recorded action outcome.
//!
//! The callback storage is `take()`n on the first dismissal, so a second
//! dismissal (or a repeated action activation) can never complete the
//! route twice.

use super::dialog::Md3Dialog;
use super::dialog_actions::Md3DialogActionActivated;
use crate::components::containment::{Md3RouteValueReceiver, attach_route_value_channel};
use crate::core::events::{DismissReason, Md3Dismissed};
use crate::foundations::theme::Md3Theme;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query};
use std::sync::mpsc::{Receiver, Sender, channel};

/// Outcome delivered to a [`show_dialog`] completion callback when an
/// action button closed the dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Md3DialogRouteOutcome {
    /// Stable identity of the activated action
    /// ([`Md3DialogAction::id`](super::Md3DialogAction)), if one was set.
    pub action_id: Option<String>,
    /// Visible label of the activated action.
    pub label: Option<String>,
    /// Why the dialog was dismissed.
    pub reason: DismissReason,
}

/// Completion callback of [`show_dialog`] / [`show_dialog_with_content`].
///
/// `Some(outcome)` when a dialog action closed the route, `None` when
/// it was dismissed without a value (Flutter's `Future<T?>`
/// completing with `null`). Fires exactly once.
pub type Md3DialogCompletion = fn(Option<Md3DialogRouteOutcome>);

/// Receiving end of a [`show_dialog_with_outcome_channel`] route: the
/// typed, capture-capable counterpart of the capture-less
/// [`Md3DialogCompletion`] fn-pointer (WP-27-3/F36).
///
/// Poll with [`Self::try_take`] after driving the app; the outer
/// `None` means the route has not completed yet, `Some(None)` is
/// Flutter's `null` completion (barrier/Escape/bare dismissal), and
/// `Some(Some(outcome))` carries the popped value.
///
/// The route sends exactly once, so after the first `Some` every later poll
/// reads `None`.
#[derive(Debug)]
pub struct Md3DialogOutcomeReceiver {
    inner: Receiver<Option<Md3DialogRouteOutcome>>,
}

impl Md3DialogOutcomeReceiver {
    /// Takes the route outcome if the route has completed (see the
    /// type docs for the three-way reading).
    pub fn try_take(&mut self) -> Option<Option<Md3DialogRouteOutcome>> {
        self.inner.try_recv().ok()
    }
}

/// Pending completion of a `show_dialog` route on the dialog surface;
/// taken on the first dismissal so the callback fires exactly once.
#[derive(Component, Debug)]
pub struct Md3DialogRoute {
    /// Completion callback, consumed by the first dismissal.
    pub on_complete: Option<Md3DialogCompletion>,
    /// Typed outcome channel (WP-27-3/F36), consumed by the first
    /// dismissal; wins over `on_complete` when both are set.
    pub outcome_sender: Option<Sender<Option<Md3DialogRouteOutcome>>>,
    /// Last action activation recorded before dismissal, carried as
    /// the route outcome (a `closes_dialog(false)` activation stays
    /// pending until a later dismissal completes the route).
    pub pending_action: Option<(Option<String>, String)>,
}

/// Records the activated action on the route so the dismissal that
/// follows (the action observer dismisses right after activating)
/// can report it as the outcome.
fn on_route_action_activated(
    activated: On<Md3DialogActionActivated>,
    mut routes: Query<&mut Md3DialogRoute>,
) {
    if let Ok(mut route) = routes.get_mut(activated.entity) {
        route.pending_action = Some((activated.action_id.clone(), activated.label.clone()));
    }
}

/// Completes the route exactly once on its first dismissal.
fn on_route_dismissed(dismissed: On<Md3Dismissed>, mut routes: Query<&mut Md3DialogRoute>) {
    let Ok(mut route) = routes.get_mut(dismissed.entity) else {
        return;
    };
    if route.on_complete.is_none() && route.outcome_sender.is_none() {
        return;
    }
    let outcome = route
        .pending_action
        .take()
        .map(|(action_id, label)| Md3DialogRouteOutcome {
            action_id,
            label: Some(label),
            reason: dismissed.reason,
        });
    // WP-27-3/F36: the typed channel wins over the fn-pointer; both
    // sinks are `take()`n, so the route still completes exactly once.
    if let Some(sender) = route.outcome_sender.take() {
        let _ = sender.send(outcome);
    } else if let Some(on_complete) = route.on_complete.take() {
        on_complete(outcome);
    }
}

/// Attaches the route completion contract to a spawned dialog surface.
fn attach_route(commands: &mut Commands, dialog: Entity, on_complete: Md3DialogCompletion) {
    attach_route_with_sender(commands, dialog, Some(on_complete), None);
}

/// Attaches the channel completion contract to a spawned dialog surface.
fn attach_route_with_sender(
    commands: &mut Commands,
    dialog: Entity,
    on_complete: Option<Md3DialogCompletion>,
    outcome_sender: Option<Sender<Option<Md3DialogRouteOutcome>>>,
) {
    commands
        .entity(dialog)
        .insert(Md3DialogRoute {
            on_complete,
            outcome_sender,
            pending_action: None,
        })
        .observe(on_route_action_activated)
        .observe(on_route_dismissed);
}

/// Shows a modal dialog route (WP-26-1/F36).
///
/// Mirrors Flutter's `showDialog` (`dialog.dart:1621-1665`): the
/// given [`Md3Dialog`] builder spawns through the stock modal path
/// and `on_complete` fires exactly once — with `Some(outcome)` when
/// a dialog action closes the route, or `None` on barrier tap,
/// Escape, or bare programmatic dismissal.
///
/// Route parameters ride the builder: [`Md3Dialog::barrier_dismissible`],
/// [`Md3Dialog::barrier_label`], [`Md3Dialog::anchor_point`],
/// [`Md3Dialog::use_safe_area`].
///
/// Returns the dialog surface entity (its route content sits under the
/// `DisplayFeatureSubScreen` wrapper inside the `Md3ModalScrim` ancestor).
#[must_use]
pub fn show_dialog(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    dialog: Md3Dialog,
    on_complete: Md3DialogCompletion,
) -> Entity {
    let mut dialog_slot = None;
    commands.entity(parent).with_children(|child| {
        dialog_slot = Some(dialog.spawn(child, theme));
    });
    let entity = dialog_slot.unwrap_or(Entity::PLACEHOLDER);
    attach_route(commands, entity, on_complete);
    entity
}

/// Shows a modal dialog route with a custom content closure
/// (WP-26-1/F36), mirroring Flutter's `showDialog(builder:)` where
/// the builder produces the dialog's child subtree.
///
/// Identical contract to [`show_dialog`]; the closure additionally
/// runs inside the surface through
/// [`Md3Dialog::spawn_with_content`] and receives the surface entity.
#[must_use]
pub fn show_dialog_with_content<F>(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    dialog: Md3Dialog,
    on_complete: Md3DialogCompletion,
    content: F,
) -> Entity
where
    F: FnOnce(&mut ChildSpawnerCommands<'_>, Entity),
{
    let mut dialog_slot = None;
    commands.entity(parent).with_children(|child| {
        dialog_slot = Some(dialog.spawn_with_content(child, theme, content));
    });
    let entity = dialog_slot.unwrap_or(Entity::PLACEHOLDER);
    attach_route(commands, entity, on_complete);
    entity
}

/// Shows a modal dialog route whose completion outcome is delivered
/// through a typed channel (WP-27-3/F36) instead of the capture-less
/// [`Md3DialogCompletion`] fn-pointer.
///
/// Identical spawn contract to [`show_dialog`]; the returned
/// [`Md3DialogOutcomeReceiver`] is the Bevy-native `Future<T?>`
/// handle — poll it with
/// [`Md3DialogOutcomeReceiver::try_take`] once the route completes.
///
/// Unlike the fn-pointer form the receiver may capture host state freely,
/// and the completion still fires exactly once.
#[must_use]
pub fn show_dialog_with_outcome_channel(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    dialog: Md3Dialog,
) -> (Entity, Md3DialogOutcomeReceiver) {
    let (sender, receiver) = channel();
    let mut dialog_slot = None;
    commands.entity(parent).with_children(|child| {
        dialog_slot = Some(dialog.spawn(child, theme));
    });
    let entity = dialog_slot.unwrap_or(Entity::PLACEHOLDER);
    attach_route_with_sender(commands, entity, None, Some(sender));
    (entity, Md3DialogOutcomeReceiver { inner: receiver })
}

/// Shows a modal dialog route with a custom content closure and a
/// typed outcome channel (WP-27-3/F36): the
/// [`show_dialog_with_content`] spawn with the
/// [`show_dialog_with_outcome_channel`] completion contract.
#[must_use]
pub fn show_dialog_with_outcome_and_content<F>(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    dialog: Md3Dialog,
    content: F,
) -> (Entity, Md3DialogOutcomeReceiver)
where
    F: FnOnce(&mut ChildSpawnerCommands<'_>, Entity),
{
    let (sender, receiver) = channel();
    let mut dialog_slot = None;
    commands.entity(parent).with_children(|child| {
        dialog_slot = Some(dialog.spawn_with_content(child, theme, content));
    });
    let entity = dialog_slot.unwrap_or(Entity::PLACEHOLDER);
    attach_route_with_sender(commands, entity, None, Some(sender));
    (entity, Md3DialogOutcomeReceiver { inner: receiver })
}

/// Shows a modal dialog route whose outcome is an arbitrary typed pop
/// value `T` (Flutter `showDialog<T>` with `Navigator.pop(value)`,
/// `dialog.dart:1621-1665`; WP-28-2/F36).
///
/// The route spawns like [`show_dialog`] and returns a typed
/// [`Md3RouteValueReceiver<T>`] polled with
/// [`Md3RouteValueReceiver::try_take`]:
///
/// - `Some(Some(value))` after
///   [`pop_route_with_value`](crate::components::containment::pop_route_with_value),
///   which emits a
///   [`Md3RouteValuePopped`](crate::components::containment::Md3RouteValuePopped)
///   event carrying `T` and then dismisses the route.
/// - `Some(None)` when the dialog is dismissed without a value (barrier,
///   Escape, or bare dismissal).
/// - `None` while pending.
///
/// The channel fires exactly once.
#[must_use]
pub fn show_dialog_with_value<T: Send + Sync + 'static>(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    dialog: Md3Dialog,
) -> (Entity, Md3RouteValueReceiver<T>) {
    let mut dialog_slot = None;
    commands.entity(parent).with_children(|child| {
        dialog_slot = Some(dialog.spawn(child, theme));
    });
    let entity = dialog_slot.unwrap_or(Entity::PLACEHOLDER);
    let receiver = attach_route_value_channel::<T>(commands, entity);
    (entity, receiver)
}

/// Shows a modal dialog route with a custom content closure and a typed
/// pop-value outcome `T` (WP-28-2/F36): the
/// [`show_dialog_with_content`] spawn with the
/// [`show_dialog_with_value`] completion contract.
#[must_use]
pub fn show_dialog_with_value_and_content<T: Send + Sync + 'static, F>(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    dialog: Md3Dialog,
    content: F,
) -> (Entity, Md3RouteValueReceiver<T>)
where
    F: FnOnce(&mut ChildSpawnerCommands<'_>, Entity),
{
    let mut dialog_slot = None;
    commands.entity(parent).with_children(|child| {
        dialog_slot = Some(dialog.spawn_with_content(child, theme, content));
    });
    let entity = dialog_slot.unwrap_or(Entity::PLACEHOLDER);
    let receiver = attach_route_value_channel::<T>(commands, entity);
    (entity, receiver)
}
