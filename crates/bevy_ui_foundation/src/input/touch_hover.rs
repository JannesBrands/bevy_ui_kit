//! Touch-only hover cleanup (see `clear_touch_only_hover_system`).

use super::gesture_core::GestureState;
use super::mouse_region::MouseRegionState;
use super::widgets::InkWellInteraction;
use bevy::ecs::entity::{Entity, EntityHashSet};
use bevy::ecs::query::{Or, With};
use bevy::ecs::system::{Local, Query, Res};
use bevy::picking::hover::{HoverMap, PickingInteraction};

/// Whether `entity` is hovered only by touch pointers in `hover_map`.
///
/// A finger entering a surface is a press, never a hover (Flutter's
/// `MouseTracker` only annotates hover for mouse, trackpad, and stylus
/// pointers), so mirrors of Bevy's pointer-aggregated
/// [`PickingInteraction`] must not read hover from an entity that only
/// touch pointers cover. An entity also covered by any non-touch
/// pointer is not touch-only: that pointer's hover stands.
#[must_use]
pub fn is_touch_only_hover(hover_map: &HoverMap, entity: Entity) -> bool {
    let mut touch = false;
    for (pointer_id, entities) in hover_map.iter() {
        if entities.contains_key(&entity) {
            if pointer_id.is_touch() {
                touch = true;
            } else {
                return false;
            }
        }
    }
    touch
}

/// Clears hover state that only touch pointers caused.
///
/// Bevy despawns a touch pointer on release without a `PointerOut`, so its
/// hover would stick forever. A surface stays `Pressed` while the finger is
/// still on it.
pub fn clear_touch_only_hover_system(
    hover_map: Option<Res<HoverMap>>,
    mut touched: Local<EntityHashSet>,
    mut surfaces: Query<
        (
            Option<&mut PickingInteraction>,
            Option<&mut GestureState>,
            Option<&mut InkWellInteraction>,
            Option<&mut MouseRegionState>,
        ),
        Or<(
            With<PickingInteraction>,
            With<GestureState>,
            With<InkWellInteraction>,
            With<MouseRegionState>,
        )>,
    >,
) {
    let Some(hover_map) = hover_map else {
        return;
    };
    let mut touch_hovering = false;
    for (pointer_id, entities) in hover_map.iter() {
        if pointer_id.is_touch() {
            touch_hovering = true;
            touched.extend(entities.keys().copied());
        }
    }
    if !touch_hovering && touched.is_empty() {
        return;
    }
    let hovered_by = |entity: Entity, touch: bool| {
        hover_map.iter().any(|(pointer_id, entities)| {
            pointer_id.is_touch() == touch && entities.contains_key(&entity)
        })
    };
    let entities: Vec<Entity> = touched.iter().copied().collect();
    for entity in entities {
        if hovered_by(entity, false) {
            touched.remove(&entity);
            continue;
        }
        let finger_gone = !hovered_by(entity, true);
        let Ok((picking, gesture, ink_well, region)) = surfaces.get_mut(entity) else {
            // Despawned surface (or no hover state to clear).
            touched.remove(&entity);
            continue;
        };
        if let Some(mut picking) = picking {
            let desired = if *picking == PickingInteraction::Pressed && !finger_gone {
                PickingInteraction::Pressed
            } else {
                PickingInteraction::None
            };
            if *picking != desired {
                *picking = desired;
            }
        }
        if let Some(mut gesture) = gesture
            && gesture.hovered
        {
            gesture.hovered = false;
        }
        if let Some(mut ink_well) = ink_well
            && ink_well.hovered
        {
            ink_well.hovered = false;
        }
        if let Some(mut region) = region
            && region.hovered
        {
            region.hovered = false;
        }
        if finger_gone {
            touched.remove(&entity);
        }
    }
}
