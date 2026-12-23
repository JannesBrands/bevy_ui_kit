//! Typed pop-value channel shared by modal dialog and sheet routes
//! (WP-28-2/F36).
//!
//! Flutter's `showDialog<T>` / `showModalBottomSheet<T>` return a
//! `Future<T?>` that completes exactly once with the value passed to
//! `Navigator.pop(value)` (`dialog.dart:1621-1665`,
//! `bottom_sheet.dart:1286-1333`) or with `null` when the route is
//! dismissed without a value.
//!
//! Bevy has no navigator or future, so the route composes this channel
//! instead:
//!
//! * [`show_dialog_with_value`](crate::components::containment::show_dialog_with_value)
//!   and its sheet counterpart attach a typed
//!   [`Md3RouteValueReceiver<T>`] to the surface;
//! * [`pop_route_with_value`] emits [`Md3RouteValuePopped<T>`] (the typed
//!   pop payload) followed by [`Md3Dismissed`] (the route close);
//! * the channel sends `Some(value)` on that pop path or `None` on a bare
//!   dismissal, and is `take()`n on the first outcome so the receiver
//!   completes exactly once.
//!
//! The sender closure is type-erased inside [`Md3RouteValueChannel`] (a
//! private component) while the generic observer boxes the popped `T`; the
//! public receiver stays statically typed.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) helpers live in a private submodule and are consumed by the sibling route modules"
)]

use crate::core::events::{DismissReason, Md3Dismissed};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query};
use bevy::prelude::EntityEvent;
use std::any::Any;
use std::sync::mpsc::{Receiver, channel};

/// Event popping a modal route with a typed value, mirroring Flutter's
/// `Navigator.pop<T>(context, value)`.
///
/// Trigger it on the dialog or sheet surface, then close the route with
/// [`Md3Dismissed`] — [`pop_route_with_value`] does both in order. `value:
/// None` records a value-less pop (same outcome as a bare dismissal).
/// Only the route value observer installed by `show_*_with_value<T>`
/// handles the matching `T`; other event instantiations are ignored.
#[derive(EntityEvent, Debug)]
pub struct Md3RouteValuePopped<T: Send + Sync + 'static> {
    /// The dialog or sheet surface being popped.
    pub entity: Entity,
    /// The value delivered to the route receiver (`None` = `null` pop).
    pub value: Option<T>,
}

/// Receiving end of a typed pop-value route (the Bevy-native `Future<T?>`
/// of `showDialog<T>` / `showModalBottomSheet<T>`).
///
/// Poll with [`Self::try_take`]: the outer `None` means the route has not
/// completed yet, `Some(Some(value))` carries the popped `T`, and
/// `Some(None)` is Flutter's `null` completion (barrier, Escape, swipe, or
/// a bare dismissal).
///
/// The route sends exactly once, so after the first `Some` every later
/// poll reads `None`.
#[derive(Debug)]
pub struct Md3RouteValueReceiver<T> {
    inner: Receiver<Option<T>>,
}

impl<T> Md3RouteValueReceiver<T> {
    /// Takes the route outcome if the route has completed (see the type
    /// docs for the three-way reading).
    pub fn try_take(&mut self) -> Option<Option<T>> {
        self.inner.try_recv().ok()
    }
}

/// Type-erased one-shot sink stored on a value route surface.
type RouteValueSender = Box<dyn FnOnce(Option<Box<dyn Any + Send + Sync>>) + Send + Sync>;

/// Pending typed value channel of a value route; taken on the first
/// dismissal so completion happens exactly once.
#[derive(Component)]
pub(crate) struct Md3RouteValueChannel {
    /// Popped value recorded by [`Md3RouteValuePopped`] before dismissal.
    pending: Option<Box<dyn Any + Send + Sync>>,
    /// Typed receiver sink, consumed on the first dismissal.
    send: Option<RouteValueSender>,
}

/// Records a typed pop payload on the route until the dismissal completes
/// it (mirrors the action-id pending record of the outcome route).
fn on_route_value_popped<T: Send + Sync + 'static>(
    mut popped: On<Md3RouteValuePopped<T>>,
    mut channels: Query<&mut Md3RouteValueChannel>,
) {
    let entity = popped.entity;
    let Ok(mut channel) = channels.get_mut(entity) else {
        return;
    };
    let value = popped.event_mut().value.take();
    channel.pending = value.map(|value| Box::new(value) as Box<dyn Any + Send + Sync>);
}

/// Completes the value channel exactly once on the route's first dismissal.
fn on_route_value_dismissed(
    dismissed: On<Md3Dismissed>,
    mut channels: Query<&mut Md3RouteValueChannel>,
) {
    let Ok(mut channel) = channels.get_mut(dismissed.entity) else {
        return;
    };
    if let Some(send) = channel.send.take() {
        send(channel.pending.take());
    }
}

/// Attaches a typed pop-value channel to a spawned route surface and returns
/// its receiver.
pub(crate) fn attach_route_value_channel<T: Send + Sync + 'static>(
    commands: &mut Commands,
    entity: Entity,
) -> Md3RouteValueReceiver<T> {
    let (sender, receiver) = channel();
    let send: RouteValueSender = Box::new(move |pending| {
        let value = pending
            .and_then(|value| value.downcast::<T>().ok())
            .map(|value| *value);
        let _ = sender.send(value);
    });
    commands
        .entity(entity)
        .insert(Md3RouteValueChannel {
            pending: None,
            send: Some(send),
        })
        .observe(on_route_value_popped::<T>)
        .observe(on_route_value_dismissed);
    Md3RouteValueReceiver { inner: receiver }
}

/// Pops a dialog or sheet route with a typed value: records `value` through
/// [`Md3RouteValuePopped`] and then closes the route with [`Md3Dismissed`]
/// (`DismissReason::Programmatic`), mirroring `Navigator.pop(value)`.
///
/// Works for routes created by `show_dialog_with_value<T>` /
/// `show_modal_bottom_sheet_with_value<T>` (and their content variants);
/// the receiver completes with `Some(value)` exactly once. Calling it on a
/// route of a different `T` (or a route without a value channel) still
/// dismisses the surface but delivers `None`.
pub fn pop_route_with_value<T: Send + Sync + 'static>(
    commands: &mut Commands,
    entity: Entity,
    value: T,
) {
    commands.trigger(Md3RouteValuePopped {
        entity,
        value: Some(value),
    });
    commands.trigger(Md3Dismissed {
        entity,
        reason: DismissReason::Programmatic,
    });
}
