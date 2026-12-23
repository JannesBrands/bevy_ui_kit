//! Delayed form-validation announcements (found-text-input WP-28-1/TXT-09).
//!
//! Flutter's `FormState._validate` gates the first validation error
//! behind `MediaQuery.supportsAnnounceOf(context)` and, on iOS, sends
//! it through a one-second delayed future
//! (`widgets/form.dart:30,405-429`).
//!
//! The foundation has no platform announcement service, so
//! `super::announce` remains the delivery sink; this module owns the
//! two pieces around it:
//!
//! * [`AnnouncementPlatform`]: the host-injectable platform profile
//!   (`defaultTargetPlatform` in Flutter, resolved from the compile
//!   target by [`AnnouncementPlatform::for_target_os`], overridable by
//!   tests and cross-target hosts).
//! * [`PendingAnnouncements`] + [`advance_pending_announcements_system`]:
//!   the one-second iOS delay queue. [`deliver_form_announcement`]
//!   routes an accepted validation error either straight into
//!   [`announce`] (every non-iOS platform) or into the queue, whose
//!   timer is advanced by the host [`Time`] delta each frame.
//!
//! Callers are responsible for the `supports_announce` gate
//! ([`crate::media_query::supports_announce_for`]) and for picking only
//! the first error of a validation pass; this module only models when
//! an accepted announcement is delivered.

use crate::numeric::positive_or;
use bevy::ecs::entity::Entity;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Res, ResMut};
use bevy::time::Time;

use super::announce;

/// The one-second iOS delay before a form validation announcement is
/// sent (Flutter `_kIOSAnnouncementDelayDuration = Duration(seconds: 1)`,
/// `widgets/form.dart:30,410`).
pub const IOS_FORM_ANNOUNCEMENT_DELAY_SECS: f32 = 1.0;

/// Host platform profile for accessibility announcements
/// (found-text-input WP-28-1/TXT-09).
///
/// Flutter checks `defaultTargetPlatform == TargetPlatform.iOS` before
/// delaying a form validation announcement
/// (`widgets/form.dart:408-429`). Bevy exposes no target-platform
/// resource, so this is a host-chosen profile whose default mirrors
/// the compile target; hosts and tests can replace it with
/// [`Self::Ios`] to exercise the delayed path anywhere.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnnouncementPlatform {
    /// Every non-iOS platform: announcements are delivered immediately.
    Other,
    /// iOS: form validation announcements wait
    /// [`IOS_FORM_ANNOUNCEMENT_DELAY_SECS`] before delivery.
    Ios,
}

impl Default for AnnouncementPlatform {
    fn default() -> Self {
        Self::for_target_os()
    }
}

impl AnnouncementPlatform {
    /// Resolves the profile for the compile target (Flutter's
    /// `defaultTargetPlatform` split for the common Bevy targets).
    #[must_use]
    pub const fn for_target_os() -> Self {
        if cfg!(target_os = "ios") {
            Self::Ios
        } else {
            Self::Other
        }
    }

    /// Returns `true` for [`Self::Ios`].
    #[must_use]
    pub const fn is_ios(self) -> bool {
        matches!(self, Self::Ios)
    }
}

/// One queued delayed announcement.
#[derive(Debug, Clone, PartialEq)]
struct PendingAnnouncement {
    /// Entity that should receive the announcement when it fires.
    entity: Entity,
    /// Announcement text to deliver after the delay.
    message: String,
    /// Seconds of host time left before `message` is delivered.
    remaining_secs: f32,
}

/// Delayed form-validation announcements awaiting the iOS timer
/// (found-text-input WP-28-1/TXT-09).
///
/// Initialised by [`UiFoundationPlugin`](crate::UiFoundationPlugin) /
/// `register_interaction_primitives`; advanced every frame by
/// [`advance_pending_announcements_system`].
#[derive(Resource, Debug, Default)]
pub struct PendingAnnouncements {
    entries: Vec<PendingAnnouncement>,
}

impl PendingAnnouncements {
    /// Queues `message` for `entity`, delivered after `delay_secs`
    /// host time has elapsed.
    fn enqueue(&mut self, entity: Entity, message: String, delay_secs: f32) {
        self.entries.push(PendingAnnouncement {
            entity,
            message,
            remaining_secs: delay_secs.max(0.0),
        });
    }

    /// Returns the number of announcements still waiting for their
    /// delay to elapse.
    #[must_use]
    pub const fn pending_count(&self) -> usize {
        self.entries.len()
    }
}

/// Delivers a form validation announcement through the shared
/// platform policy (found-text-input WP-28-1/TXT-09).
///
/// Immediate on [`AnnouncementPlatform::Other`], queued for
/// [`IOS_FORM_ANNOUNCEMENT_DELAY_SECS`] on
/// [`AnnouncementPlatform::Ios`] when the [`PendingAnnouncements`]
/// resource exists (a host without the foundation plugin falls back to
/// immediate delivery rather than dropping the message).
///
/// The `supports_announce` gate and first-error selection stay at the
/// call sites; empty messages are ignored like in [`announce`].
pub fn deliver_form_announcement(
    commands: &mut Commands,
    pending: Option<&mut PendingAnnouncements>,
    platform: AnnouncementPlatform,
    entity: Entity,
    message: &str,
) {
    if message.is_empty() {
        return;
    }
    if platform.is_ios()
        && let Some(pending) = pending
    {
        pending.enqueue(entity, message.to_owned(), IOS_FORM_ANNOUNCEMENT_DELAY_SECS);
        return;
    }
    announce(commands, entity, message, accesskit::Live::Assertive);
}

/// Advances the iOS announcement delay queue by the frame delta and
/// fires every entry whose delay has elapsed (found-text-input
/// WP-28-1/TXT-09).
///
/// Mirrors Flutter `Future.delayed(_kIOSAnnouncementDelayDuration)`
/// (`widgets/form.dart:410-420`); entries targeting despawned
/// entities are dropped silently.
pub fn advance_pending_announcements_system(
    time: Option<Res<Time>>,
    pending: Option<ResMut<PendingAnnouncements>>,
    mut commands: Commands,
) {
    let Some(mut pending) = pending else {
        return;
    };
    if pending.entries.is_empty() {
        return;
    }
    let delta = time.as_deref().map_or(0.0, Time::delta_secs);
    let delta = positive_or(delta, 0.0);
    let mut due: Vec<PendingAnnouncement> = Vec::new();
    pending.entries.retain_mut(|entry| {
        if delta > 0.0 {
            // Accumulate in f64-ish precision via subtraction; the
            // delay is one second and deltas are frame-sized.
            entry.remaining_secs -= delta;
        }
        if entry.remaining_secs <= f32::EPSILON {
            due.push(entry.clone());
            false
        } else {
            true
        }
    });
    for entry in due {
        if commands.get_entity(entry.entity).is_ok() {
            announce(
                &mut commands,
                entry.entity,
                &entry.message,
                accesskit::Live::Assertive,
            );
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::expect_used,
    reason = "inline tests assert on the just-triggered announcement component"
)]
mod tests {
    use super::{
        AnnouncementPlatform, IOS_FORM_ANNOUNCEMENT_DELAY_SECS, PendingAnnouncements,
        advance_pending_announcements_system, deliver_form_announcement,
    };
    use crate::a11y::AnnounceOverride;
    use bevy::app::{App, Update};
    use bevy::ecs::entity::Entity;
    use bevy::ecs::system::{Commands, Local, ResMut};
    use bevy::time::{Time, TimeUpdateStrategy, Virtual};
    use std::time::Duration;

    fn app_with_queue() -> App {
        let mut app = App::new();
        app.add_plugins(bevy::MinimalPlugins);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
        // The test advances in 500 ms host-time steps; lift the
        // virtual clock's default 250 ms per-frame delta clamp.
        app.world_mut()
            .resource_mut::<Time<Virtual>>()
            .set_max_delta(Duration::from_secs(60));
        app.world_mut()
            .insert_resource(PendingAnnouncements::default());
        app.add_systems(Update, advance_pending_announcements_system);
        app
    }

    #[test]
    fn platform_default_matches_the_compile_target() {
        let expected = if cfg!(target_os = "ios") {
            AnnouncementPlatform::Ios
        } else {
            AnnouncementPlatform::Other
        };
        assert_eq!(AnnouncementPlatform::default(), expected);
        assert_eq!(AnnouncementPlatform::for_target_os(), expected);
        assert!(AnnouncementPlatform::Ios.is_ios());
        assert!(!AnnouncementPlatform::Other.is_ios());
    }

    #[test]
    fn ios_profile_queues_for_one_second_then_announces() {
        let mut app = app_with_queue();
        let entity = app.world_mut().spawn_empty().id();
        app.add_systems(
            Update,
            move |mut commands: Commands,
                  mut pending: ResMut<PendingAnnouncements>,
                  mut queued: Local<bool>| {
                if !*queued {
                    *queued = true;
                    deliver_form_announcement(
                        &mut commands,
                        Some(&mut pending),
                        AnnouncementPlatform::Ios,
                        entity,
                        "Required",
                    );
                }
            },
        );
        app.update();
        assert!(
            app.world().get::<AnnounceOverride>(entity).is_none(),
            "iOS delays the announcement"
        );
        assert_eq!(
            app.world()
                .resource::<PendingAnnouncements>()
                .pending_count(),
            1
        );
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            500,
        )));
        app.update();
        assert!(app.world().get::<AnnounceOverride>(entity).is_none());
        app.update();
        let announcement = app
            .world()
            .get::<AnnounceOverride>(entity)
            .expect("after one second the queued announcement fires");
        assert_eq!(announcement.message, "Required");
        assert_eq!(announcement.live, accesskit::Live::Assertive);
        const { assert!(IOS_FORM_ANNOUNCEMENT_DELAY_SECS > 0.5) };
    }

    #[test]
    fn other_profile_announces_immediately() {
        let mut app = App::new();
        app.add_plugins(bevy::MinimalPlugins);
        app.world_mut()
            .insert_resource(PendingAnnouncements::default());
        let entity: Entity = app.world_mut().spawn_empty().id();
        app.add_systems(
            Update,
            move |mut commands: Commands,
                  mut pending: ResMut<PendingAnnouncements>,
                  mut queued: Local<bool>| {
                if !*queued {
                    *queued = true;
                    deliver_form_announcement(
                        &mut commands,
                        Some(&mut pending),
                        AnnouncementPlatform::Other,
                        entity,
                        "Required",
                    );
                }
            },
        );
        app.update();
        assert!(app.world().get::<AnnounceOverride>(entity).is_some());
        assert_eq!(
            app.world()
                .resource::<PendingAnnouncements>()
                .pending_count(),
            0
        );
    }
}
