//! Helper functions that several modules of this test binary use.

#![allow(clippy::expect_used, reason = "test code")]

use super::common::theme;
use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::picking::events::Pointer;
use bevy::picking::pointer::{Location, PointerId};
use bevy::prelude::Vec2;
use bevy::text::{FontSize, TextFont};
use bevy_ui_cupertino::components::actions::{CupertinoButton, CupertinoContextMenuAction};

/// Builds a headless pointer at a window-logical position.
pub(crate) fn pointer_at(position: Vec2) -> Pointer {
    Pointer::new(
        PointerId::Mouse,
        Location {
            target: NormalizedRenderTarget::None {
                width: 1280,
                height: 720,
            },
            position,
        },
    )
}

/// Exact px font size of `entity` (CUP-22 assertions).
pub(crate) fn font_px(app: &App, entity: Entity) -> f32 {
    match app
        .world()
        .get::<TextFont>(entity)
        .expect("text font")
        .font_size
    {
        FontSize::Px(size) => size,
        other => panic!("expected px font size, got {other:?}"),
    }
}

/// Finds the spawned action row with `label` (mirrored from the
/// `context_menu` module's helper for the split).
pub(crate) fn find_action(app: &mut App, label: &str) -> Entity {
    let mut query = app
        .world_mut()
        .query::<(Entity, &CupertinoContextMenuAction)>();
    let world = app.world();
    query
        .iter(world)
        .find(|(_, action)| action.label == label)
        .map(|(entity, _)| entity)
        .expect("action row")
}

/// Spawns a button under `parent` (the `button` module's helper,
/// mirrored here for the split).
pub(crate) fn spawn_button(app: &mut App, parent: Entity, button: CupertinoButton) -> Entity {
    let theme = theme(app);
    let mut commands = app.world_mut().commands();
    button.spawn(&mut commands, parent, &theme)
}
