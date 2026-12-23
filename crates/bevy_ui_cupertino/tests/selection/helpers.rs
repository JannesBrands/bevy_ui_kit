//! Helper functions that several modules of this test binary use.

#![allow(clippy::expect_used, reason = "test code")]

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::ui::ComputedNode;
use bevy_ui_cupertino::components::selection::CupertinoSwitchState;

/// Reads the switch state component.
pub(crate) fn switch_state(app: &App, switch: Entity) -> CupertinoSwitchState {
    app.world()
        .entity(switch)
        .get::<CupertinoSwitchState>()
        .expect("switch state")
        .clone()
}

pub(crate) fn fake_root_layout(app: &mut App, control: Entity, width: f32, height: f32) {
    app.world_mut().entity_mut(control).insert(ComputedNode {
        size: Vec2::new(width, height),
        inverse_scale_factor: 1.0,
        ..ComputedNode::default()
    });
}
