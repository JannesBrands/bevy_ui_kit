//! Helper functions that several modules of this test binary use.

#![allow(clippy::expect_used, reason = "test code")]

use super::common::hit_data;
use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::picking::events::{Pointer, PointerDrag, PointerPress};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::ui::{BackgroundColor, ComputedNode, UiGlobalTransform};

pub(crate) fn fake_action_layout(
    app: &mut App,
    actions: &[Entity],
    width: f32,
    height: f32,
    vertical: bool,
) {
    for (index, action) in actions.iter().enumerate() {
        let position = if vertical {
            bevy::math::Vec2::new(width * 0.5, height * (index as f32 + 0.5))
        } else {
            bevy::math::Vec2::new(width * (index as f32 + 0.5), height * 0.5)
        };
        app.world_mut().entity_mut(*action).insert((
            ComputedNode {
                size: bevy::math::Vec2::new(width, height),
                inverse_scale_factor: 1.0,
                ..ComputedNode::default()
            },
            UiGlobalTransform::from_xy(position.x, position.y),
        ));
    }
}

pub(crate) fn pointer_at(position: bevy::math::Vec2) -> Pointer {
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

pub(crate) fn press_entity(app: &mut App, entity: Entity, position: bevy::math::Vec2) {
    app.world_mut().trigger(PointerPress {
        entity,
        pointer: pointer_at(position),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    app.update();
}

pub(crate) fn drag_entity(app: &mut App, entity: Entity, position: bevy::math::Vec2) {
    app.world_mut().trigger(PointerDrag {
        entity,
        pointer: pointer_at(position),
        button: PointerButton::Primary,
        distance: position,
        delta: position,
    });
    app.update();
}

pub(crate) fn background(app: &App, entity: Entity) -> bevy::color::Color {
    app.world()
        .entity(entity)
        .get::<BackgroundColor>()
        .expect("background colour")
        .0
}
