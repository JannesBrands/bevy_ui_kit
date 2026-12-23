//! Shared helpers for text input unit tests.

use bevy::app::App;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;

/// Closeness assert for the non-binary-exact Flutter decimals.
pub(super) fn assert_close(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() < 0.0001,
        "{actual} should be within tolerance of {expected}"
    );
}

pub(super) fn find_one<T: Component>(app: &mut App) -> Entity {
    let mut query = app.world_mut().query::<(Entity, &T)>();
    query
        .iter(app.world())
        .next()
        .map_or(Entity::PLACEHOLDER, |(entity, _)| entity)
}
