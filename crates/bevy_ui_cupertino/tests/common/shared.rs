//! Helper functions that several test binaries use.

#![allow(
    dead_code,
    clippy::expect_used,
    clippy::redundant_pub_crate,
    reason = "shared test code, not every binary uses every helper"
)]

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerClick, PointerDragEnd};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy_ui_cupertino::components::navigation::CupertinoTabItemMarker;
use std::time::Duration;

pub(crate) fn linearize(channel: f32) -> f32 {
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

/// Triggers a primary pointer click on `item` (the hit entity), letting the
/// event propagate to the `TabList` root exactly as the picking backend
/// would deliver it, then flushes and advances the app.
pub(crate) fn click_tab(app: &mut App, item: Entity) {
    app.world_mut().trigger(PointerClick {
        entity: item,
        pointer: Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None {
                    width: 1280,
                    height: 720,
                },
                position: Vec2::ZERO,
            },
        ),
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        duration: Duration::from_millis(10),
        count: 1,
    });
    app.world_mut().flush();
    app.update();
}

/// Builds a minimal hit description for direct picking-event injection.
pub(crate) fn hit_data() -> HitData {
    HitData::new(Entity::PLACEHOLDER, 0.0, None, None)
}

/// Builds a headless pointer for direct picking-event injection.
pub(crate) fn pointer() -> Pointer {
    Pointer::new(
        PointerId::Mouse,
        Location {
            target: NormalizedRenderTarget::None {
                width: 1280,
                height: 720,
            },
            position: Vec2::new(8.0, 8.0),
        },
    )
}

pub(crate) fn composite_over(fg: Color, bg: (f32, f32, f32)) -> (f32, f32, f32) {
    let c = fg.to_srgba();
    (
        c.red.mul_add(c.alpha, bg.0 * (1.0 - c.alpha)),
        c.green.mul_add(c.alpha, bg.1 * (1.0 - c.alpha)),
        c.blue.mul_add(c.alpha, bg.2 * (1.0 - c.alpha)),
    )
}

/// sRGB channels of `fg` composited over opaque white.
pub(crate) fn over_white(fg: Color) -> [f32; 3] {
    let c = fg.to_srgba();
    [
        c.red.mul_add(c.alpha, 1.0 - c.alpha),
        c.green.mul_add(c.alpha, 1.0 - c.alpha),
        c.blue.mul_add(c.alpha, 1.0 - c.alpha),
    ]
}

/// Triggers the end of a primary-button pointer drag on `entity`.
pub(crate) fn end_drag(app: &mut App, entity: Entity, distance: Vec2) {
    app.world_mut().trigger(PointerDragEnd {
        entity,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance,
    });
}

/// Returns the interactive entity of the tab at `index`.
pub(crate) fn tab_item(app: &mut App, index: usize) -> Entity {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &CupertinoTabItemMarker)>();
    query
        .iter(world)
        .find_map(|(entity, marker)| (marker.index == index).then_some(entity))
        .expect("tab item")
}
