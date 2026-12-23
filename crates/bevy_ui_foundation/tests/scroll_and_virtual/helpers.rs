//! Helper functions that several modules of this test binary use.

#![allow(clippy::expect_used, reason = "test code")]

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::picking::events::{Pointer, PointerDrag, PointerDragEnd};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::ui::{Node, Val};
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::scroll::{SliverItemPosition, SliverViewportState};
use std::sync::{Arc, Mutex};

use bevy_ui_foundation::prelude::*;

pub(crate) fn trigger_drag_with(
    app: &mut App,
    entity: Entity,
    pointer: Pointer,
    distance: Vec2,
    delta: Vec2,
) {
    app.world_mut().trigger(PointerDrag {
        entity,
        pointer,
        button: PointerButton::Primary,
        distance,
        delta,
    });
}

pub(crate) fn pointer_with_id(id: PointerId) -> Pointer {
    Pointer::new(
        id,
        Location {
            target: NormalizedRenderTarget::None {
                width: 800,
                height: 600,
            },
            position: Vec2::new(100.0, 100.0),
        },
    )
}

pub(crate) fn trigger_drag_end_with(
    app: &mut App,
    entity: Entity,
    pointer: Pointer,
    distance: Vec2,
) {
    app.world_mut().trigger(PointerDragEnd {
        entity,
        pointer,
        button: PointerButton::Primary,
        distance,
    });
}

pub(crate) fn viewport_state_of(app: &App, entity: Entity) -> SliverViewportState {
    app.world()
        .entity(entity)
        .get::<SliverViewportState>()
        .unwrap()
        .clone()
}

pub(crate) fn offset_y(app: &App, root: Entity) -> f32 {
    app.world()
        .entity(root)
        .get::<ScrollViewState>()
        .unwrap()
        .offset
        .y
}

/// Factory for measured-list tests: spawns a node whose height is
/// read from the shared cell at spawn time (the test changes it
/// between phases; already-materialized items keep their size).
pub(crate) fn measured_factory(
    height_cell: Arc<Mutex<f32>>,
) -> impl Fn(usize, &mut bevy::ecs::system::Commands, Entity) -> Entity + Send + Sync + 'static {
    move |_index, commands, parent| {
        let height = *height_cell.lock().unwrap();
        let entity = commands
            .spawn(Node {
                height: Val::Px(height),
                width: Val::Px(120.0),
                ..Default::default()
            })
            .id();
        commands.entity(parent).add_child(entity);
        entity
    }
}

pub(crate) fn state_of(app: &App, entity: Entity) -> ScrollViewState {
    app.world()
        .entity(entity)
        .get::<ScrollViewState>()
        .unwrap()
        .clone()
}

pub(crate) fn text_item(
    index: usize,
    commands: &mut bevy::ecs::system::Commands,
    parent: Entity,
) -> Entity {
    UiText::new(format!("Item {index}")).spawn_into(commands, Some(parent))
}

pub(crate) fn item_positions(app: &mut App, section: usize) -> Vec<SliverItemPosition> {
    let mut query = app.world_mut().query::<&SliverItemPosition>();
    let mut positions: Vec<SliverItemPosition> = query
        .iter(app.world())
        .copied()
        .filter(|position| position.section_index == section)
        .collect();
    positions.sort_by_key(|position| position.item_index);
    positions
}

pub(crate) fn header_item(
    shrink_offset: f32,
    overlaps_content: bool,
    commands: &mut bevy::ecs::system::Commands,
    parent: Entity,
) -> Entity {
    UiText::new(format!("hdr {shrink_offset} {overlaps_content}"))
        .spawn_into(commands, Some(parent))
}

pub(crate) fn offset_x(app: &App, root: Entity) -> f32 {
    app.world()
        .entity(root)
        .get::<ScrollViewState>()
        .unwrap()
        .offset
        .x
}

pub(crate) fn offset_of(app: &App, root: Entity) -> Vec2 {
    app.world()
        .entity(root)
        .get::<ScrollViewState>()
        .unwrap()
        .offset
}
