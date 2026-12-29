//! Headless integration tests for the Cupertino text input and feedback
//! components.
//!
//! The suite runs on `MinimalPlugins` plus the Cupertino foundations and the
//! two component plugins - no renderer, window, asset server, or input plugin.
//! Keyboard input is injected as `KeyboardInput` messages; widget activation
//! is triggered as the semantic `Activate` entity event. Time is driven
//! explicitly through `TimeUpdateStrategy::ManualDuration`, so rotation,
//! scrollbar fades, and refresh retraction are deterministic.

// Test assertions intentionally use unwrap/expect/panic and exact float
// comparisons against the values the systems under test just wrote.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::ResMut;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};

use bevy_ui_cupertino::components::feedback::CupertinoRefreshTriggered;
use bevy_ui_cupertino::components::text_inputs::{
    CupertinoSearchSuffixTapped, CupertinoSubmitted, CupertinoTextChanged,
    CupertinoTextSelectionAction, CupertinoTextSelectionActionKind,
    CupertinoTextSelectionToolbarButton,
};

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

#[path = "text_inputs_feedback/activity_solve.rs"]
mod activity_solve;
#[path = "text_inputs_feedback/feedback.rs"]
mod feedback;
#[path = "text_inputs_feedback/helpers.rs"]
#[allow(clippy::redundant_pub_crate)]
mod helpers;
#[path = "text_inputs_feedback/keyboard_editing.rs"]
mod keyboard_editing;
#[path = "text_inputs_feedback/linear_indicator.rs"]
mod linear_indicator;
#[path = "text_inputs_feedback/parity_wp14.rs"]
mod parity_wp14;
#[path = "text_inputs_feedback/scrollbar_drag.rs"]
mod scrollbar_drag;
#[path = "text_inputs_feedback/text_fields.rs"]
mod text_fields;
#[path = "text_inputs_feedback/visual_navigation.rs"]
mod visual_navigation;
#[path = "text_inputs_feedback/wp11_form_rows.rs"]
mod wp11_form_rows;
#[path = "text_inputs_feedback/wp14_text_fields.rs"]
mod wp14_text_fields;
#[path = "text_inputs_feedback/wp29_1_found_text.rs"]
mod wp29_1_found_text;

/// Tolerance for accumulated `f32` clock rounding.
const EPS: f32 = 1e-4;

/// Semantic events captured by the global observers.
#[derive(Resource, Default)]
struct Captured {
    changed: Vec<(Entity, String)>,
    submitted: Vec<Entity>,
    suffix_tapped: Vec<Entity>,
    toolbar: Vec<(Entity, CupertinoTextSelectionActionKind)>,
    refresh: Vec<Entity>,
}

/// Builds a pressed keyboard message.
const fn keyboard(key_code: KeyCode, logical_key: Key) -> KeyboardInput {
    KeyboardInput {
        key_code,
        logical_key,
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    }
}

/// Queues one keyboard message.
fn write_key(app: &mut App, input: KeyboardInput) {
    assert!(
        app.world_mut().write_message(input).is_some(),
        "keyboard message buffer is registered"
    );
}

/// Queues one character per scalar value of `text`.
fn type_text(app: &mut App, text: &str) {
    for character in text.chars() {
        let buffer = character.to_string();
        write_key(
            app,
            keyboard(KeyCode::KeyA, Key::Character(buffer.as_str().into())),
        );
    }
}

/// Installs observers that record every semantic component event.
fn capture_events(app: &mut App) {
    app.init_resource::<Captured>();
    app.add_observer(
        |event: On<CupertinoTextChanged>, mut captured: ResMut<Captured>| {
            captured.changed.push((event.entity, event.text.clone()));
        },
    );
    app.add_observer(
        |event: On<CupertinoSubmitted>, mut captured: ResMut<Captured>| {
            captured.submitted.push(event.entity);
        },
    );
    app.add_observer(
        |event: On<CupertinoSearchSuffixTapped>, mut captured: ResMut<Captured>| {
            captured.suffix_tapped.push(event.entity);
        },
    );
    app.add_observer(
        |event: On<CupertinoTextSelectionAction>, mut captured: ResMut<Captured>| {
            captured.toolbar.push((event.entity, event.action));
        },
    );
    app.add_observer(
        |event: On<CupertinoRefreshTriggered>, mut captured: ResMut<Captured>| {
            captured.refresh.push(event.entity);
        },
    );
}

/// Finds the toolbar button performing `action`.
fn toolbar_button(app: &mut App, action: CupertinoTextSelectionActionKind) -> Entity {
    let mut query = app
        .world_mut()
        .query::<(Entity, &CupertinoTextSelectionToolbarButton)>();
    let world = app.world();
    query
        .iter(world)
        .find(|(_, button)| button.action == action)
        .map(|(entity, _)| entity)
        .expect("toolbar offers the action")
}
