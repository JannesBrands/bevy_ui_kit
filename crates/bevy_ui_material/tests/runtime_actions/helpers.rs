//! Helper functions that several modules of this test binary use.

#![allow(clippy::expect_used, reason = "test code")]

use super::common::{children_of, painted_of};
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::prelude::Text;
use bevy_ui_material::components::actions::Md3ButtonIcon;
use bevy_ui_material::core::events::Md3MultiSelectionChanged;
use std::sync::{Arc, Mutex};

/// Observes `Md3MultiSelectionChanged` and records the complete index set.
pub(crate) fn observe_multi(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<Vec<usize>>>> {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Md3MultiSelectionChanged>| {
            sink.lock()
                .expect("multi selection log")
                .push(event.indices.clone());
        });
    events
}

/// Returns the built-in label child of `entity` (on the painted surface).
pub(crate) fn label_child(app: &App, entity: Entity) -> Entity {
    children_of(app, painted_of(app, entity))
        .into_iter()
        .find(|child| {
            app.world().get::<Md3ButtonIcon>(*child).is_none()
                && app.world().get::<Text>(*child).is_some()
        })
        .expect("label child")
}
