//! Helper functions that several modules of this test binary use.

#![allow(clippy::expect_used, reason = "test code")]

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::prelude::{Color, Text, TextColor};
use bevy_ui_cupertino::components::pickers::{
    BandContainerKind, CupertinoWheelBandCopy, CupertinoWheelLayout,
};

/// Returns the item column of a wheel root.
pub(crate) fn wheel_column(app: &App, entity: Entity) -> Entity {
    app.world()
        .entity(entity)
        .get::<CupertinoWheelLayout>()
        .expect("wheel layout")
        .column
}

/// Painted colour of one wheel's band copy slot by kind and text
/// (the copy carries the row's paint while the original hides).
pub(crate) fn band_copy_color(
    app: &mut App,
    wheel: Entity,
    kind: BandContainerKind,
    text: &str,
) -> Option<Color> {
    let mut query = app
        .world_mut()
        .query::<(&CupertinoWheelBandCopy, &Text, &TextColor)>();
    query
        .iter(app.world_mut())
        .find(|(copy, label, _)| copy.wheel == wheel && copy.kind == kind && label.0 == text)
        .map(|(_, _, colour)| colour.0)
}
