//! Announcement sync for pure form validation passes (found-text-input
//! WP-28-1/TXT-09).
//!
//! [`FormFieldState::validate_with`] and
//! [`FormGroupState::validate_with`]/[`FormGroupState::validate_granularly`]
//! stay ordinary pure methods without `Commands` or `Entity` access.
//! They arm their first resulting error on a private pending slot,
//! and the systems here consume it on the ordinary ECS schedule:
//!
//! * an entity-bound [`FormFieldState`] announces its own error on the
//!   field entity;
//! * a [`FormGroupState`] component announces its first error on the
//!   form entity;
//! * a [`FormGroupState`] resource announces its first error on the
//!   entity carrying the matching [`FormFieldState::id`] when one
//!   exists (the bare-form shape; without such an entity there is no
//!   accessible node to point the announcement at).
//!
//! Every delivery goes through the same `supports_announce` gate and
//! platform delay as the design-crate form syncs and the bare blur
//! system, so the pure paths match Flutter's
//! `FormState._validate` (`widgets/form.dart:395-431`): first error
//! only, gated by `MediaQuery.supportsAnnounce`, delayed by one second
//! on iOS.

use super::forms::{FormFieldState, FormGroupState};
use crate::a11y::{AnnouncementPlatform, PendingAnnouncements, deliver_form_announcement};
use crate::media_query::{MediaQueryData, MediaQueryDataComponent, supports_announce_for};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::Without;
use bevy::ecs::resource::IsResource;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::ui::Node;

/// Delivers the error armed by [`FormFieldState::validate_with`] for
/// entity-bound fields (found-text-input WP-28-1/TXT-09). Registered
/// in `Update` by `register_interaction_primitives`.
#[allow(
    clippy::too_many_arguments,
    reason = "ECS system signature: the optional media/platform/pending resources preserve the standalone host contract"
)]
pub fn sync_form_field_validation_announcements_system(
    mut commands: Commands,
    media: Option<Res<MediaQueryData>>,
    media_components: Query<&MediaQueryDataComponent>,
    parents: Query<&ChildOf>,
    platform: Option<Res<AnnouncementPlatform>>,
    mut pending_announcements: Option<ResMut<PendingAnnouncements>>,
    mut fields: Query<(Entity, &mut FormFieldState), Without<IsResource>>,
) {
    let platform = platform.as_deref().copied().unwrap_or_default();
    for (entity, mut field) in &mut fields {
        // Peek through the immutable deref so untouched fields never
        // bump change detection (the bridge syncs on Changed).
        if field.pending_announcement().is_none() {
            continue;
        }
        let Some(message) = field.take_pending_announcement() else {
            continue;
        };
        if message.is_empty()
            || !supports_announce_for(entity, media.as_deref(), &media_components, &parents)
        {
            continue;
        }
        deliver_form_announcement(
            &mut commands,
            pending_announcements.as_deref_mut(),
            platform,
            entity,
            &message,
        );
    }
}

/// Delivers the first error armed by [`FormGroupState::validate_with`]
/// / [`FormGroupState::validate_granularly`] (found-text-input
/// WP-28-1/TXT-09).
///
/// A group attached to a UI entity (one carrying a [`Node`], the form
/// root) announces on that entity; a resource-only group (no `Node`)
/// announces on the entity carrying the matching first invalid
/// [`FormFieldState::id`], falling back to the group entity itself
/// when no matching field entity exists.
///
/// Registered in `Update` by `register_interaction_primitives`.
#[allow(
    clippy::too_many_arguments,
    reason = "ECS system signature: the optional media/platform/pending resources preserve the standalone host contract"
)]
pub fn sync_form_group_validation_announcements_system(
    mut commands: Commands,
    media: Option<Res<MediaQueryData>>,
    media_components: Query<&MediaQueryDataComponent>,
    parents: Query<&ChildOf>,
    platform: Option<Res<AnnouncementPlatform>>,
    mut pending_announcements: Option<ResMut<PendingAnnouncements>>,
    mut groups: Query<(Entity, &mut FormGroupState, Option<&Node>)>,
    field_entities: Query<(Entity, &FormFieldState), Without<IsResource>>,
) {
    let platform = platform.as_deref().copied().unwrap_or_default();

    for (entity, mut group, node) in &mut groups {
        if !group.has_pending_announcement() {
            continue;
        }
        let Some((field_id, message)) = group.take_pending_announcement() else {
            continue;
        };
        if message.is_empty() {
            continue;
        }
        let target = if node.is_some() {
            entity
        } else {
            field_entities
                .iter()
                .find(|(_, field)| field.id == field_id)
                .map_or(entity, |(field_entity, _)| field_entity)
        };
        if !supports_announce_for(target, media.as_deref(), &media_components, &parents) {
            continue;
        }
        deliver_form_announcement(
            &mut commands,
            pending_announcements.as_deref_mut(),
            platform,
            target,
            &message,
        );
    }
}
