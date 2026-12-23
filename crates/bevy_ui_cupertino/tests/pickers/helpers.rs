//! Helper functions that several modules of this test binary use.

#![allow(clippy::expect_used, reason = "test code")]

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy_ui_cupertino::components::pickers::CupertinoWheelLayout;

/// Returns the item column of a wheel root.
pub(crate) fn wheel_column(app: &App, entity: Entity) -> Entity {
    app.world()
        .entity(entity)
        .get::<CupertinoWheelLayout>()
        .expect("wheel layout")
        .column
}
