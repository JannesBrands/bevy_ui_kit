//! Helper functions that several modules of this test binary use.

#![allow(clippy::expect_used, reason = "test code")]

use super::common::{children_of, test_app_with_ui};
use bevy::app::App;
use bevy::asset::Handle;
use bevy::ecs::entity::Entity;
use bevy::ui::{Node, Val};

pub(crate) fn only_child(app: &App, parent: Entity) -> Entity {
    let children = children_of(app, parent);
    assert_eq!(children.len(), 1, "expected exactly one child");
    children[0]
}

/// Real-layout app plus a loaded font handle. `UiFoundationPlugin`'s Bevy
/// feature set does not enable `bevy_text`'s embedded default font, so
/// headless shaping needs an explicit font asset (the workspace Roboto).
pub(crate) fn font_test_app() -> (App, Handle<bevy::text::Font>) {
    let mut app = test_app_with_ui();
    let font = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<bevy::text::Font>>()
        .add(bevy::text::Font::from_bytes(
            include_bytes!("../../../../assets/fonts/Roboto-Regular.ttf").to_vec(),
        ));
    (app, font)
}

pub(crate) fn settle(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

/// Pins an entity's node to a fixed logical width so its text wraps/clips
/// against a real bound instead of shrink-wrapping.
pub(crate) fn constrain_width(app: &mut App, entity: Entity, width: f32) {
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<Node>()
        .expect("UI node")
        .width = Val::Px(width);
}
