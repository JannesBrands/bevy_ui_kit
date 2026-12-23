//! Helper functions that several modules of this test binary use.

#![allow(clippy::expect_used, reason = "test code")]

use super::write_key;
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};

/// Queues one keyboard message with an explicit press state (the
/// Cupertino dispatch tracks modifiers from the message stream).
pub(crate) fn write_state(app: &mut App, key_code: KeyCode, logical_key: Key, state: ButtonState) {
    write_key(
        app,
        KeyboardInput {
            key_code,
            logical_key,
            state,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        },
    );
}
