//! Helper functions that several test binaries use.

#![allow(
    dead_code,
    clippy::expect_used,
    clippy::redundant_pub_crate,
    reason = "shared test code, not every binary uses every helper"
)]

use super::{children_of, hit_data, pointer};
use bevy::app::App;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::picking::events::PointerPress;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::{Color, Node, Vec2};
use bevy::text::{FontVariationTag, FontVariations, TextColor};
use bevy::ui::{ComputedNode, UiGlobalTransform, Val};
use bevy_ui_material::components::containment::Md3ListItemIndex;
use bevy_ui_material::components::navigation::Md3NavigationIndicator;
use bevy_ui_material::components::selection::Md3SubmenuPanel;
use bevy_ui_material::core::a11y::Md3KeyboardActivated;
use bevy_ui_material::core::events::{Md3CheckboxChanged, Md3CheckboxValue};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

pub(crate) fn node(app: &App, entity: Entity) -> Node {
    app.world()
        .entity(entity)
        .get::<Node>()
        .expect("node")
        .clone()
}

/// Laid-out logical rect of `entity` under a real `UiPlugin` layout
/// (same conversion as the tooltip portal tests).
pub(crate) fn laid_out_rect(app: &App, entity: Entity) -> bevy::math::Rect {
    let entity_ref = app.world().entity(entity);
    let computed = entity_ref.get::<ComputedNode>().expect("computed node");
    let inverse = computed.inverse_scale_factor;
    let centre = entity_ref
        .get::<UiGlobalTransform>()
        .expect("global transform")
        .translation
        * inverse;
    bevy::math::Rect::from_center_size(centre, computed.size() * inverse)
}

/// Returns every descendant of `root` in depth-first order.
pub(crate) fn descendants(app: &App, root: Entity) -> Vec<Entity> {
    let world = app.world();
    let mut collected = Vec::new();
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        let Some(list) = world.entity(entity).get::<Children>() else {
            continue;
        };
        for child in list.iter().copied() {
            collected.push(child);
            stack.push(child);
        }
    }
    collected
}

/// Seeds a fake laid-out rect (center + size) on `entity`.
pub(crate) fn seed_rect(app: &mut App, entity: Entity, center: Vec2, size: Vec2) {
    app.world_mut().entity_mut(entity).insert((
        ComputedNode {
            size,
            ..ComputedNode::default()
        },
        UiGlobalTransform::from_translation(center),
    ));
}

/// Collects the logical indices of all materialized list items.
pub(crate) fn item_indices(app: &mut App, list: Entity) -> Vec<usize> {
    let children = children_of(app, list);
    let world = app.world_mut();
    let mut query = world.query::<&Md3ListItemIndex>();
    let world = &*world;
    children
        .iter()
        .filter_map(|child| query.get(world, *child).ok().map(|index| index.0))
        .collect()
}

/// Expected Material Symbols `FILL` variation coordinates of an icon glyph:
/// `1.0` is the filled design Flutter's `selectedIcon` codepoints paint,
/// `0.0` the outline design.
pub(crate) fn icon_fill_variations(filled: bool) -> FontVariations {
    FontVariations::builder()
        .set(
            FontVariationTag::new(b"FILL"),
            if filled { 1.0 } else { 0.0 },
        )
        .build()
}

/// Finds the submenu panel entity of `menu`, if any.
pub(crate) fn submenu_panel(app: &mut App, menu: Entity) -> Option<Entity> {
    let world = app.world_mut();
    let mut query = world.query_filtered::<(Entity, &Md3SubmenuPanel), With<Md3SubmenuPanel>>();
    query
        .iter(world)
        .find(|(_, panel)| panel.parent_menu == menu)
        .map(|(entity, _)| entity)
}

/// Returns the resolved extent of an axis, preferring the minimum bound.
pub(crate) const fn effective_extent(explicit: Val, minimum: Val) -> f32 {
    let explicit = match explicit {
        Val::Px(value) => value,
        _ => 0.0,
    };
    let minimum = match minimum {
        Val::Px(value) => value,
        _ => 0.0,
    };
    if minimum > explicit {
        minimum
    } else {
        explicit
    }
}

/// Advances `frames` deterministic frames.
pub(crate) fn settle_frames(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

/// Returns the resolved text colour of `entity`.
pub(crate) fn text_color(app: &App, entity: Entity) -> Color {
    app.world()
        .entity(entity)
        .get::<TextColor>()
        .expect("text colour")
        .0
}

/// Returns the first descendant of `root` that carries the marker `M`.
pub(crate) fn find_marked<M: Component>(app: &App, root: Entity) -> Option<Entity> {
    descendants(app, root)
        .into_iter()
        .find(|entity| app.world().entity(*entity).get::<M>().is_some())
}

/// Observes `Md3CheckboxChanged` and records the tri-state values.
pub(crate) fn observe_checkbox(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<Md3CheckboxValue>>> {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Md3CheckboxChanged>| {
            sink.lock().expect("checkbox log").push(event.state);
        });
    events
}

/// Observes and counts `Md3KeyboardActivated` events on one entity.
pub(crate) fn observe_keyboard_activated(app: &mut App, entity: Entity) -> Arc<AtomicUsize> {
    let count = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&count);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |_: On<Md3KeyboardActivated>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });
    count
}

/// Sets the input focus without going through a pointer or key press.
pub(crate) fn focus(app: &mut App, entity: Entity) {
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(entity, FocusCause::Navigated);
}

/// Returns the first entity that carries `C`.
pub(crate) fn find_component<C: Component>(app: &mut App) -> Entity {
    let world = app.world_mut();
    let mut query = world.query_filtered::<Entity, With<C>>();
    let world = &*world;
    query
        .iter(world)
        .next()
        .expect("component entity should exist")
}

pub(crate) fn press_on(app: &mut App, entity: Entity) {
    app.world_mut().trigger(PointerPress {
        entity,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
}

/// Returns the number of indicators currently flagged as selected.
pub(crate) fn selected_indicator_count(app: &mut App) -> usize {
    let world = app.world_mut();
    let mut query = world.query::<&Md3NavigationIndicator>();
    query
        .iter(world)
        .filter(|indicator| indicator.selected)
        .count()
}

/// Returns every selected navigation indicator.
pub(crate) fn selected_indicators(app: &mut App) -> Vec<Entity> {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &Md3NavigationIndicator)>();
    query
        .iter(world)
        .filter_map(|(entity, indicator)| indicator.selected.then_some(entity))
        .collect()
}

/// Returns the layout `Display` of `entity`'s root node (menu members and
/// the collapsed extended-FAB label leave layout with `Display::None`,
/// re-audit B03 — read on the entity itself, never the painted surface).
pub(crate) fn display_of(app: &App, entity: Entity) -> bevy::ui::Display {
    app.world()
        .entity(entity)
        .get::<Node>()
        .expect("node")
        .display
}
