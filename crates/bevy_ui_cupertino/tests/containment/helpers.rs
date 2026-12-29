//! Helper functions that several modules of this test binary use.

#![allow(clippy::expect_used, reason = "test code")]

use super::common::hit_data;
use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::color::{Alpha as _, Color};
use bevy::ecs::entity::Entity;
use bevy::picking::events::{Pointer, PointerDrag, PointerPress};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::ui::{BackgroundColor, ComputedNode, UiGlobalTransform};
use bevy_ui_cupertino::components::containment::{
    ACTION_SHEET_BACKGROUND_COLOR, ACTION_SHEET_DIVIDER_COLOR, CUPERTINO_MODAL_BARRIER_COLOR,
    saturated_modal_backdrop, solved_dialog_surface_color,
};
use bevy_ui_cupertino::foundations::colors::CupertinoDynamicColor;
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

/// Expected painted colour of a modal divider under the
/// neighbour-edge model (see `divider_paint_color` in the kit):
/// Flutter's pixel `p` blends backdrop `B`, surface `S` and
/// divider `D` with coverage `c = min(1, thickness × dpr)`; the
/// kit colour is exact-solved to land on `p` over its own surface
/// backdrop. Reimplemented here from the model formula so the
/// tests pin the model, not the solver.
#[allow(
    clippy::too_many_arguments,
    reason = "the model pixel needs every resolved input spelled out"
)]
pub(crate) fn adjusted_divider_color(
    theme: &CupertinoThemeData,
    normal: CupertinoDynamicColor,
    hidden: CupertinoDynamicColor,
    surface_backdrop: CupertinoDynamicColor,
    backdrop: CupertinoDynamicColor,
    thickness_dp: f32,
    inverse_scale_factor: f32,
) -> Color {
    let dpr = 1.0 / inverse_scale_factor;
    let coverage = (thickness_dp * dpr).clamp(0.0, 1.0);
    let edge = (1.0 - coverage) / 2.0;
    let surface = theme.resolved_color(&hidden);
    let divider = theme.resolved_color(&normal);
    let lerp = |from: Color, toward: Color, t: f32| -> Color {
        let a = from.to_srgba();
        let b = toward.to_srgba();
        Color::srgba(
            (b.red - a.red).mul_add(t, a.red),
            (b.green - a.green).mul_add(t, a.green),
            (b.blue - a.blue).mul_add(t, a.blue),
            1.0,
        )
    };
    let mut pixel = theme.resolved_color(&backdrop);
    pixel = lerp(pixel, surface, edge * surface.alpha());
    pixel = lerp(pixel, divider, coverage * divider.alpha());
    pixel = lerp(pixel, surface, edge * surface.alpha());
    // Exact-solve to `pixel` over the kit backdrop (the same
    // minimum-alpha construction as the kit's `exact_color_to`).
    let target = pixel.to_linear();
    let bg = theme.resolved_color(&surface_backdrop).to_linear();
    let needed = |t: f32, b: f32| {
        if t < b {
            if b > 0.0 { (b - t) / b } else { 0.0 }
        } else if t > b {
            if b < 1.0 { (t - b) / (1.0 - b) } else { 0.0 }
        } else {
            0.0
        }
    };
    let alpha = needed(target.red, bg.red)
        .max(needed(target.green, bg.green))
        .max(needed(target.blue, bg.blue))
        .clamp(0.0, 1.0);
    if alpha <= 0.0 {
        return Color::NONE;
    }
    let channel = |t: f32, b: f32| ((1.0 - alpha).mul_add(-b, t) / alpha).clamp(0.0, 1.0);
    Color::LinearRgba(bevy::color::LinearRgba::new(
        channel(target.red, bg.red),
        channel(target.green, bg.green),
        channel(target.blue, bg.blue),
        alpha,
    ))
}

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

pub(crate) fn background(app: &App, entity: Entity) -> Color {
    app.world()
        .entity(entity)
        .get::<BackgroundColor>()
        .expect("background colour")
        .0
}

/// Expected idle colour of a dialog divider (separator over the
/// dialog surface, saturated backdrop) at scale factor 1.0.
pub(crate) fn adjusted_dialog_divider(theme: &CupertinoThemeData, inline_preview: bool) -> Color {
    let dimmed = if inline_preview {
        theme.scaffold_background_color
    } else {
        CUPERTINO_MODAL_BARRIER_COLOR.blend_over(theme.scaffold_background_color)
    };
    adjusted_divider_color(
        theme,
        bevy_ui_cupertino::foundations::colors::CupertinoColors::SEPARATOR,
        bevy_ui_cupertino::components::containment::DIALOG_SURFACE_COLOR,
        solved_dialog_surface_color(theme, inline_preview).blend_over(dimmed),
        saturated_modal_backdrop(theme, inline_preview),
        0.3,
        1.0,
    )
}

/// Expected idle colour of an action-sheet divider at scale 1.0.
pub(crate) fn adjusted_sheet_divider(theme: &CupertinoThemeData, inline_preview: bool) -> Color {
    let dimmed = if inline_preview {
        theme.scaffold_background_color
    } else {
        CUPERTINO_MODAL_BARRIER_COLOR.blend_over(theme.scaffold_background_color)
    };
    let solved_bg = ACTION_SHEET_BACKGROUND_COLOR.solved_against_backdrop(&dimmed, |fg, bg, _b| {
        if fg.alpha() >= 1.0 {
            fg
        } else {
            bevy_ui_foundation::srgb_exact_color(fg, bg, fg.alpha())
        }
    });
    adjusted_divider_color(
        theme,
        ACTION_SHEET_DIVIDER_COLOR,
        ACTION_SHEET_BACKGROUND_COLOR,
        solved_bg.blend_over(dimmed),
        dimmed,
        0.3,
        1.0,
    )
}
