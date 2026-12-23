//! Generic activation-feedback requests (WP-24-6 / B16).
//!
//! Flutter fires platform feedback (haptic/sound plumbing) from its
//! `Feedback.forTap`/`forLongPress` calls when a button activates,
//! gated by the widget's `enableFeedback` flag
//! (`button_style_button.dart:451-452,560`).
//!
//! Bevy has no haptic or sound surface to drive, so the foundation
//! equivalent is this entity event: widget runtimes trigger it at
//! their activation point unless their style disables feedback, and
//! hosts observe it to run their own haptics/sound. Surfaces without
//! an interested observer pay a single no-op trigger.

use bevy::ecs::entity::Entity;
use bevy::ecs::event::EntityEvent;

/// Requests platform feedback (haptics/sound) for an activation.
///
/// Triggered by the MD3 action runtime on `Activate` unless the
/// surface's style sets `enable_feedback = Some(false)` (Flutter
/// `ButtonStyle.enableFeedback`, `button_style_button.dart:451-452`).
/// The host interprets the request; the foundation itself performs
/// no platform feedback.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FeedbackRequested {
    /// The activated surface requesting feedback.
    pub entity: Entity,
}
