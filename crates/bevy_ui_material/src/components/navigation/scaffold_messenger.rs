//! Scaffold messenger: delivers queued snackbars to a scaffold host.
//!
//! Flutter's `ScaffoldMessengerState` (`material/scaffold.dart:314-472`)
//! owns the snackbar queue and presents its front entry in every
//! registered `Scaffold`'s snackbar slot, completing a
//! `SnackBarClosedReason` future per snackbar.
//!
//! Bevy/ECS has no future-per-widget idiom, so this messenger instead
//! wraps the existing [`Md3SnackbarQueue`] FIFO in a [`Resource`] and a
//! sync system: [`Md3ScaffoldMessenger::show`] assigns the queue id, the
//! sync spawns the queue front into the registered scaffold's snackbar
//! host.
//!
//! Dismissal is reported through the crate's existing
//! [`Md3Dismissed`]/[`DismissReason`] events (timer expiry, hide, and
//! remove all map to [`DismissReason::Programmatic`], the same reason the
//! legacy queue timer already used).
//!
//! Registration is deliberately singular (plan F02/M01 simplification):
//! the messenger delivers to one host — either the entity passed to
//! [`Md3ScaffoldMessenger::register_host`], or the snackbar host of the
//! first [`Md3ScaffoldState`] the sync visits.
//!
//! Flutter's "show simultaneously on all scaffolds" behaviour is not
//! reproduced.

use bevy::ecs::entity::Entity;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::time::Time;

use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::With;

use crate::components::communication::feedback::{
    Md3Snackbar, Md3SnackbarClipWrapper, Md3SnackbarEntry, Md3SnackbarQueue, Md3SnackbarTransition,
};
use crate::core::events::{DismissReason, Md3Dismissed};
use crate::foundations::theme::Md3Theme;

use super::scaffold::Md3ScaffoldState;

/// Which queue a hosted snackbar came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Md3MessengerSource {
    /// The messenger's own [`Md3SnackbarQueue`], fed by `show`.
    Own,
    /// The shared standalone [`Md3SnackbarQueue`] resource, fed directly
    /// by hosts that push entries themselves.
    Legacy,
}

/// The snackbar currently hosted by the messenger, if any.
#[derive(Debug, Clone)]
struct Md3MessengerActive {
    /// Queue id of the hosted entry.
    id: u64,
    /// Which queue the entry came from.
    source: Md3MessengerSource,
    /// Spawned surface entity (a child of the snackbar host).
    surface: Entity,
    /// Close reason once a hide/remove/timer expiry is in flight.
    closing: Option<DismissReason>,
    /// Whether the exit transition was started on the surface.
    exit_started: bool,
    /// Whether the surface despawns immediately instead of exiting.
    remove_immediately: bool,
}

/// Messenger resource owning the FIFO whose front entry a scaffold hosts.
///
/// Hosts feed it through [`Self::show`]; the sync system
/// ([`sync_md3_scaffold_messenger_system`], registered by
/// `Md3NavigationPlugin`) spawns the front into the registered host,
/// advances its timer, despawns it when it leaves the queue, and spawns
/// the next entry — FIFO, one at a time, exactly like Flutter's
/// `_snackBars` list (`scaffold.dart:348,400-406`).
#[derive(Resource, Debug, Default, Clone)]
pub struct Md3ScaffoldMessenger {
    queue: Md3SnackbarQueue,
    host: Option<Entity>,
    active: Option<Md3MessengerActive>,
    pending_events: Vec<(Entity, DismissReason)>,
}

impl Md3ScaffoldMessenger {
    /// Returns the messenger's own queue.
    #[must_use]
    pub const fn queue(&self) -> &Md3SnackbarQueue {
        &self.queue
    }

    /// Returns the messenger's own queue for mutation.
    ///
    /// Prefer [`Self::show`]/[`Self::hide_current`]/[`Self::remove_current`]/
    /// [`Self::clear`] — direct queue edits bypass the hosted-surface
    /// bookkeeping, though the sync still reconciles a front entry that
    /// vanished from the queue by despawning its surface.
    #[must_use]
    pub const fn queue_mut(&mut self) -> &mut Md3SnackbarQueue {
        &mut self.queue
    }

    /// Returns the number of entries in the messenger's queue, including
    /// the hosted front entry.
    #[must_use]
    pub fn queued_len(&self) -> usize {
        self.queue.len()
    }

    /// Returns `true` when the messenger's queue is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// Returns the currently registered delivery host, if any.
    #[must_use]
    pub const fn host(&self) -> Option<Entity> {
        self.host
    }

    /// Registers `host` as the delivery target (an entity snackbars are
    /// spawned as children of — usually a scaffold's
    /// `snackbar_host_entity`).
    ///
    /// An explicit registration wins over scaffold discovery in the sync;
    /// registering a dead entity is detected and ignored on the next sync.
    pub const fn register_host(&mut self, host: Entity) {
        self.host = Some(host);
    }

    /// Clears any explicit host registration; the sync falls back to
    /// scaffold discovery.
    pub const fn unregister_host(&mut self) {
        self.host = None;
    }

    /// Returns the queue id of the currently hosted snackbar, if any.
    #[must_use]
    pub fn active_id(&self) -> Option<u64> {
        self.active.as_ref().map(|active| active.id)
    }

    /// Returns the currently hosted snackbar surface entity, if any.
    #[must_use]
    pub fn active_surface(&self) -> Option<Entity> {
        self.active.as_ref().map(|active| active.surface)
    }

    /// Returns `true` while the hosted snackbar is closing (hide, remove,
    /// or timer expiry in flight).
    #[must_use]
    pub fn is_closing(&self) -> bool {
        self.active
            .as_ref()
            .is_some_and(|active| active.closing.is_some())
    }

    /// Queues `snackbar` for delivery and returns its assigned id.
    ///
    /// Mirrors `ScaffoldMessengerState.showSnackBar`
    /// (`scaffold.dart:314-384`) minus the reason future: the id is the
    /// stable handle hosts pass to [`Self::remove`] style calls and
    /// observe through [`Md3Dismissed`]. Entries shown before any host
    /// registers simply wait at the front of the queue.
    #[must_use]
    pub fn show(&mut self, snackbar: Md3Snackbar) -> u64 {
        self.queue.push(snackbar)
    }

    /// Hides the current snackbar by running its normal exit transition.
    ///
    /// Mirrors `hideCurrentSnackBar` (`scaffold.dart:441-459`): the entry
    /// stays at the queue front while the surface exits, then leaves the
    /// queue and the next entry spawns. When nothing is hosted yet, the
    /// front entry is dropped directly. Returns `true` when a snackbar
    /// was current (or queued at the front).
    pub fn hide_current(&mut self) -> bool {
        match self.active.as_mut() {
            Some(active) => {
                if active.closing.is_some() {
                    return false;
                }
                active.closing = Some(DismissReason::Programmatic);
                true
            }
            None => self.queue.dismiss_current().is_some_and(|entry| {
                self.record_dismissal(&entry);
                true
            }),
        }
    }

    /// Removes the current snackbar immediately, without its exit
    /// transition.
    ///
    /// Mirrors `removeCurrentSnackBar` (`scaffold.dart:419-436`): the
    /// surface despawns on the next sync and the next queued entry spawns
    /// right behind it. Returns `true` when a snackbar was current (or
    /// queued at the front).
    pub fn remove_current(&mut self) -> bool {
        match self.active.as_mut() {
            Some(active) => {
                if active.remove_immediately {
                    return false;
                }
                active.closing = Some(DismissReason::Programmatic);
                active.remove_immediately = true;
                true
            }
            None => self.queue.dismiss_current().is_some_and(|entry| {
                self.record_dismissal(&entry);
                true
            }),
        }
    }

    /// Clears every waiting snackbar while the current one hides.
    ///
    /// Mirrors `clearSnackBars` (`scaffold.dart:461-472`): entries behind
    /// the front are dropped (their `for_entity` targets, if any, receive
    /// [`Md3Dismissed`] with [`DismissReason::Programmatic`]), and the
    /// current snackbar runs its normal exit.
    pub fn clear(&mut self) {
        for entry in self.queue.remove_waiting() {
            self.record_dismissal(&entry);
        }
        let _ = self.hide_current();
    }

    /// Removes the queued entry `id` from the messenger's own queue.
    ///
    /// When `id` is the hosted front entry this behaves like
    /// [`Self::remove_current`]. Returns `true` when the id was found
    /// (hosted or waiting).
    pub fn remove(&mut self, id: u64) -> bool {
        if self.active.as_ref().is_some_and(|active| active.id == id) {
            return self.remove_current();
        }
        self.queue.dismiss(id).is_some_and(|entry| {
            self.record_dismissal(&entry);
            true
        })
    }

    /// Records the dismissal event for an entry leaving without a hosted
    /// surface (dropped before spawn), flushing on the next sync.
    fn record_dismissal(&mut self, entry: &Md3SnackbarEntry) {
        if let Some(entity) = entry.entity {
            self.pending_events
                .push((entity, DismissReason::Programmatic));
        }
    }

    /// Removes the messenger-owned entry matching a hosted surface's
    /// action/close activation.
    ///
    /// The surface entry carries the queue id assigned by [`Self::show`];
    /// the message guard keeps a manually spawned surface (id `0`) from
    /// colliding with an unrelated first messenger entry. Used by the
    /// snackbar action/close observers.
    pub(crate) fn dismiss_for_entry(&mut self, id: u64, message: &str) -> Option<Md3SnackbarEntry> {
        let is_front = self
            .queue
            .current()
            .is_some_and(|current| current.id == id && current.message == message);
        if is_front {
            self.queue.dismiss(id)
        } else {
            None
        }
    }
}

/// Pops the hosted entry out of whichever queue it came from.
fn pop_active_entry(
    messenger: &mut Md3ScaffoldMessenger,
    legacy_queue: &mut Option<ResMut<Md3SnackbarQueue>>,
    active: &Md3MessengerActive,
) -> Option<Md3SnackbarEntry> {
    match active.source {
        Md3MessengerSource::Own => messenger.queue.dismiss(active.id),
        Md3MessengerSource::Legacy => legacy_queue
            .as_mut()
            .and_then(|queue| queue.dismiss(active.id)),
    }
}

/// Delivers the messenger queue front to the registered scaffold host.
///
/// Registered by `Md3NavigationPlugin` in `Update`. Each run:
///
/// 1. flushes dismissal events recorded by `hide_current`/`remove_current`/
///    `clear` for entries that never reached a host;
/// 2. resolves the host (explicit registration wins, else the first
///    scaffold's snackbar host);
/// 3. reconciles the hosted surface — a surface whose entry left its
///    queue externally (action/close activation, legacy timer expiry)
///    despawns without a duplicate event, an explicitly closing surface
///    exits (or despawns immediately for remove) and then reports
///    [`Md3Dismissed`], and the hosted own-queue entry's timer advances
///    here (expiry starts the same closing path);
/// 4. spawns the next queue front (the messenger's own queue first, then
///    the shared [`Md3SnackbarQueue`] resource) into the host.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive hosted-surface reconciliation: flush, host resolve, close handling, spawn"
)]
pub fn sync_md3_scaffold_messenger_system(
    mut commands: Commands,
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    mut messenger: ResMut<Md3ScaffoldMessenger>,
    mut legacy_queue: Option<ResMut<Md3SnackbarQueue>>,
    entities: Query<Entity>,
    scaffolds: Query<&Md3ScaffoldState>,
    mut transitions: Query<&mut Md3SnackbarTransition>,
    parents: Query<&ChildOf>,
    clip_wrappers: Query<(), With<Md3SnackbarClipWrapper>>,
) {
    // Despawning a hosted surface removes its clip wrapper too (the
    // wrapper owns the surface and carries its inset padding), so no empty
    // wrapper is left in the snackbar host.
    let despawn_surface = |commands: &mut Commands, surface: Entity| {
        let root = parents
            .get(surface)
            .ok()
            .map(ChildOf::parent)
            .filter(|parent| clip_wrappers.get(*parent).is_ok())
            .unwrap_or(surface);
        commands.entity(root).despawn();
    };
    for (entity, reason) in std::mem::take(&mut messenger.pending_events) {
        commands.trigger(Md3Dismissed { entity, reason });
    }

    let host = messenger
        .host
        .filter(|host| entities.get(*host).is_ok())
        .or_else(|| {
            scaffolds
                .iter()
                .next()
                .map(|state| state.snackbar_host_entity)
        });
    messenger.host = host;

    let mut active = messenger.active.take();
    if let Some(current) = active.as_mut() {
        let surface_alive = transitions.get(current.surface).is_ok();
        if !surface_alive {
            // The host (or the surface itself) was despawned externally;
            // the queue entry, if still present, is re-spawned below when
            // a host resolves again.
            active = None;
        } else if let Some(reason) = current.closing {
            if current.remove_immediately {
                let entry = pop_active_entry(&mut messenger, &mut legacy_queue, current);
                let target = entry
                    .and_then(|entry| entry.entity)
                    .unwrap_or(current.surface);
                despawn_surface(&mut commands, current.surface);
                commands.trigger(Md3Dismissed {
                    entity: target,
                    reason,
                });
                active = None;
            } else if !current.exit_started {
                if let Ok(mut transition) = transitions.get_mut(current.surface) {
                    transition.begin_exit();
                }
                current.exit_started = true;
            } else {
                let finished = transitions
                    .get(current.surface)
                    .map_or(true, |transition| transition.exit >= 1.0);
                if finished {
                    let entry = pop_active_entry(&mut messenger, &mut legacy_queue, current);
                    let target = entry
                        .and_then(|entry| entry.entity)
                        .unwrap_or(current.surface);
                    despawn_surface(&mut commands, current.surface);
                    commands.trigger(Md3Dismissed {
                        entity: target,
                        reason,
                    });
                    active = None;
                }
            }
        } else {
            let still_queued = match current.source {
                Md3MessengerSource::Own => messenger.queue.contains(current.id),
                Md3MessengerSource::Legacy => legacy_queue
                    .as_ref()
                    .and_then(|queue| queue.current())
                    .is_some_and(|front| front.id == current.id),
            };
            if !still_queued {
                // Removed externally: the action/close observers and the
                // legacy timer already reported the dismissal, so the
                // surface just goes away.
                despawn_surface(&mut commands, current.surface);
                active = None;
            } else if current.source == Md3MessengerSource::Own {
                // Flutter creates the dismissal timer only once the
                // entrance animation completes (`material/scaffold.dart:
                // 407-412`), so the visible entry's timer does not run
                // during its `250 ms` entrance (re-audit F12).
                let entered = transitions
                    .get(current.surface)
                    .is_ok_and(|transition| transition.enter >= 1.0);
                if entered {
                    let delta_secs = time.as_ref().map_or(0.0, |time| time.delta_secs());
                    if let Some(front) = messenger.queue.current_mut()
                        && front.advance(delta_secs)
                    {
                        current.closing = Some(DismissReason::Programmatic);
                    }
                }
            }
        }
    }
    messenger.active = active;

    if messenger.active.is_none()
        && let Some(host) = host
    {
        let desired = messenger.queue.current().cloned().map_or_else(
            || {
                legacy_queue
                    .as_ref()
                    .and_then(|queue| queue.current().cloned())
                    .map(|entry| (Md3MessengerSource::Legacy, entry))
            },
            |entry| Some((Md3MessengerSource::Own, entry)),
        );
        if let Some((source, entry)) = desired {
            // The fallback keeps headless hosts without the theme
            // resource working (the plugin normally installs one).
            let theme = theme
                .as_deref()
                .map_or_else(Md3Theme::default, Clone::clone);
            let surface = Md3Snackbar::spawn_entry(entry.clone(), &mut commands, host, &theme);
            messenger.active = Some(Md3MessengerActive {
                id: entry.id,
                source,
                surface,
                closing: None,
                exit_started: false,
                remove_immediately: false,
            });
        }
    }
}
