//! Runtime ancestor direction for text alignment.
//!
//! Flutter resolves `TextAlign.start`/`end` (and `Text.textDirection`)
//! against the ambient `Directionality` of the nearest ancestor
//! (`widgets/basic.dart:177-183,202-204`; `widgets/text.dart:620-621,
//! 766-768`). This foundation carries that direction on two complementary
//! tracks:
//!
//! * the spawn-time scope [`crate::layout::Directionality`], which
//!   `UiText::spawn_into` reads synchronously (the Bevy equivalent of a
//!   widget build), and
//! * this runtime component [`UiDirectionality`], which a host inserts
//!   on any ancestor entity (a pane, a window root, a builder node) and
//!   which [`sync_ui_text_style_system`](super::sync_ui_text_style_system)
//!   re-resolves against live: inserting, changing, or removing it
//!   re-derives the `TextLayout.justify` of `UiText`-owned descendants
//!   with no respawn.
//!
//! Precedence for one `UiText` root (nearest rule per layer): an explicit
//! `UiText::direction` wins, then the nearest [`UiDirectionality`]
//! ancestor, then the spawn-time `Directionality` captured at spawn
//! (stored on the text's base style), then the historical physical
//! mapping (`None`).

use crate::core::MAX_ANCESTOR_WALK;
use crate::layout::TextDirection;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;

/// Ambient text direction for a subtree, in ECS-component form
/// (Flutter's `Directionality`, `widgets/basic.dart:177-180`).
///
/// Insert it on any ancestor entity — a window/pane root or a builder
/// node — and `UiText`-owned descendants resolve their logical
/// (`Start`/`End`) alignment against the nearest such component at or
/// above them through
/// [`sync_ui_text_style_system`](super::sync_ui_text_style_system).
/// The spawn-time scope [`crate::layout::Directionality`] remains the
/// mechanism for builder trees (see the module docs for precedence);
/// this component exists for imperative trees and live changes, where
/// no synchronous spawn recursion is in flight.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UiDirectionality {
    /// The text direction this ancestor establishes for its subtree.
    pub direction: TextDirection,
}

impl UiDirectionality {
    /// Creates an ancestor direction of `direction`.
    #[must_use]
    pub const fn new(direction: TextDirection) -> Self {
        Self { direction }
    }

    /// Creates a left-to-right ancestor direction.
    #[must_use]
    pub const fn ltr() -> Self {
        Self::new(TextDirection::Ltr)
    }

    /// Creates a right-to-left ancestor direction.
    #[must_use]
    pub const fn rtl() -> Self {
        Self::new(TextDirection::Rtl)
    }
}

impl Default for UiDirectionality {
    /// Flutter's `Directionality` has no default instance; the LTR
    /// scope is the documented fallback for a bare component.
    fn default() -> Self {
        Self::ltr()
    }
}

impl From<TextDirection> for UiDirectionality {
    fn from(direction: TextDirection) -> Self {
        Self::new(direction)
    }
}

/// Finds the nearest [`UiDirectionality`] at or above `entity` and
/// returns its direction, or `None` when no ancestor carries one.
///
/// The walk starts at the entity itself and follows [`ChildOf`]
/// upwards for at most [`MAX_ANCESTOR_WALK`] links (the shared
/// malformed-hierarchy guard), mirroring `nearest_text_scaler`.
#[must_use]
pub fn nearest_ui_directionality(
    entity: Entity,
    directions: &bevy::ecs::system::Query<&UiDirectionality>,
    parents: &bevy::ecs::system::Query<&ChildOf>,
) -> Option<TextDirection> {
    let mut current = Some(entity);
    for _ in 0..=MAX_ANCESTOR_WALK {
        let node = current?;
        if let Ok(value) = directions.get(node) {
            return Some(value.direction);
        }
        current = parents.get(node).ok().map(ChildOf::parent);
    }
    None
}
