//! Helper functions that several modules of this test binary use.

#![allow(clippy::expect_used, reason = "test code")]

use super::common::tab_items;
use super::common::{children_of, pointer};
use super::{finish_drawer_settle, label_node, subtree};
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::picking::events::{PointerDrag, PointerDragEnd};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::Text;
use bevy::ui::{ComputedNode, ScrollPosition, UiGlobalTransform};
use bevy_ui_material::components::navigation::{
    Md3AppBarToolbarRow, Md3NavigationIcon, Md3NavigationItem, Md3NavigationRailGroup,
};

/// Fabricates measured tab/label sizes like the div5 geometry tests.
pub(crate) fn fabricate(app: &mut App, tabs: Entity, tab_widths: &[f32], label_widths: &[f32]) {
    let items = tab_items(app);
    let mut x = 100.0;
    for (position, (entity, _)) in items.iter().enumerate() {
        app.world_mut()
            .entity_mut(*entity)
            .get_mut::<ComputedNode>()
            .expect("tab layout node")
            .size = Vec2::new(tab_widths[position], 48.0);
        app.world_mut()
            .entity_mut(*entity)
            .insert(UiGlobalTransform::from_translation(Vec2::new(
                // The translation of a node is its center.
                x + tab_widths[position] / 2.0,
                0.0,
            )));
        x += tab_widths[position];
        if let Some(label) = label_node(app, *entity) {
            app.world_mut()
                .entity_mut(label)
                .get_mut::<ComputedNode>()
                .expect("label layout node")
                .size = Vec2::new(label_widths[position], 16.0);
        }
    }
    app.world_mut()
        .entity_mut(tabs)
        .insert(UiGlobalTransform::from_translation(Vec2::new(100.0, 0.0)));
}

pub(crate) fn label_of(app: &App, item: Entity, text: &str) -> Entity {
    subtree(app, item)
        .into_iter()
        .find(|entity| {
            app.world().get::<Md3NavigationIcon>(*entity).is_none()
                && app
                    .world()
                    .get::<Text>(*entity)
                    .is_some_and(|label| label.0 == text)
        })
        .expect("destination label")
}

pub(crate) fn toolbar_row(app: &App, bar: Entity) -> Entity {
    children_of(app, bar)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3AppBarToolbarRow>()
                .is_some()
        })
        .expect("toolbar row")
}

/// Finds the `Md3NavigationRailGroup` wrapper of a non-scrollable
/// rail (WP-26-6/NAV-01).
pub(crate) fn group_wrapper(app: &App, rail: Entity) -> Entity {
    subtree(app, rail)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3NavigationRailGroup>()
                .is_some()
        })
        .expect("rail group wrapper")
}

/// Fires one primary-button drag event on `entity` and runs a frame.
pub(crate) fn drag(app: &mut App, entity: Entity, delta: Vec2) {
    app.world_mut().trigger(PointerDrag {
        entity,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: delta,
        delta,
    });
    app.update();
}

pub(crate) fn item_of(app: &App, root: Entity, index: usize) -> Entity {
    subtree(app, root)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Md3NavigationItem>(*entity)
                .is_some_and(|item| item.index == index)
        })
        .expect("navigation item")
}

/// Releases a drag on `entity` and settles the drawer transition.
pub(crate) fn release_and_settle(app: &mut App, entity: Entity, distance: Vec2) {
    app.world_mut().trigger(PointerDragEnd {
        entity,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance,
    });
    finish_drawer_settle(app);
}

pub(crate) fn set_offset(app: &mut App, scroll: Entity, y: f32) {
    app.world_mut()
        .entity_mut(scroll)
        .get_mut::<ScrollPosition>()
        .expect("scroll position")
        .0 = Vec2::new(0.0, y);
}
