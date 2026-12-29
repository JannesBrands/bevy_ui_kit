//! Helper functions that several modules of this test binary use.

#![allow(
    clippy::expect_used,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::suboptimal_flops,
    reason = "test code"
)]

use bevy::app::App;
use bevy::color::Color;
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

/// Composites `fg` over an opaque `backdrop` the way Bevy renders
/// (linear space) and returns the resulting sRGB bytes.
pub(crate) fn composite_over(fg: Color, backdrop: Color) -> [u8; 3] {
    use bevy::color::Alpha as _;
    let fg_lin = fg.to_linear();
    let bg_lin = backdrop.to_linear();
    let a = fg.alpha();
    let mix = |f: f32, b: f32| {
        let lin = f.mul_add(a, b * (1.0 - a));
        let srgb = if lin <= 0.003_130_8 {
            lin * 12.92
        } else {
            1.055 * lin.powf(1.0 / 2.4) - 0.055
        };
        (srgb * 255.0).round() as u8
    };
    [
        mix(fg_lin.red, bg_lin.red),
        mix(fg_lin.green, bg_lin.green),
        mix(fg_lin.blue, bg_lin.blue),
    ]
}
