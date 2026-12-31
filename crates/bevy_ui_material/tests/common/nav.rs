//! Navigation-widget inspection helpers shared by the MD3 suites.

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::With;
use bevy::prelude::Node;
use bevy::ui::Val;

use bevy_ui_material::components::navigation::{
    Md3NavigationDestination, Md3NavigationIndicator, Md3NavigationItem, Md3NavigationScrim,
    Md3TabItem,
};
use bevy_ui_material::core::assets::Md3IconId;

use super::children_of;

/// Returns `count` destinations with stable labels and rotating icons.
pub(crate) fn destinations(count: usize) -> Vec<Md3NavigationDestination> {
    let icons = [Md3IconId::Home, Md3IconId::Settings, Md3IconId::Star];
    (0..count)
        .map(|index| {
            let id = u32::try_from(index).expect("destination index fits in u32");
            let icon = icons[index % icons.len()].clone();
            Md3NavigationDestination::new(id, format!("Destination {index}"), icon)
        })
        .collect()
}

/// Collects `(entity, index)` pairs for rendered navigation items, sorted by
/// index.
pub(crate) fn navigation_items(app: &mut App) -> Vec<(Entity, usize)> {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &Md3NavigationItem)>();
    let mut items: Vec<(Entity, usize)> = query
        .iter(world)
        .map(|(entity, item)| (entity, item.index))
        .collect();
    items.sort_by_key(|(_, index)| *index);
    items
}

/// Collects `(entity, index)` pairs for rendered tabs, sorted by index.
pub(crate) fn tab_items(app: &mut App) -> Vec<(Entity, usize)> {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &Md3TabItem)>();
    let mut items: Vec<(Entity, usize)> = query
        .iter(world)
        .map(|(entity, tab)| (entity, tab.index))
        .collect();
    items.sort_by_key(|(_, index)| *index);
    items
}

/// Returns every navigation scrim in the world.
pub(crate) fn scrims(app: &mut App) -> Vec<Entity> {
    let world = app.world_mut();
    let mut query = world.query_filtered::<Entity, With<Md3NavigationScrim>>();
    query.iter(world).collect()
}

/// Returns the indicator that belongs to `item`.
///
/// Bar and tab items keep the indicator as a direct child; drawer items
/// keep it behind a clip wrapper (grandchild).
pub(crate) fn indicator_of(app: &App, item: Entity) -> Option<Entity> {
    if app
        .world()
        .entity(item)
        .get::<Md3NavigationIndicator>()
        .is_some()
    {
        return Some(item);
    }
    for child in children_of(app, item) {
        if app
            .world()
            .entity(child)
            .get::<Md3NavigationIndicator>()
            .is_some()
        {
            return Some(child);
        }
        if let Some(grandchild) = children_of(app, child).into_iter().find(|grandchild| {
            app.world()
                .entity(*grandchild)
                .get::<Md3NavigationIndicator>()
                .is_some()
        }) {
            return Some(grandchild);
        }
    }
    None
}

/// Returns the pixel `left` of an indicator node currently sliding.
pub(crate) fn indicator_left_px(app: &App, indicator: Entity) -> Option<f32> {
    match app.world().entity(indicator).get::<Node>()?.left {
        Val::Px(left) => Some(left),
        _ => None,
    }
}
