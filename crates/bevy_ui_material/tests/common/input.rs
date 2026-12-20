//! Pointer-driving and event-observing helpers shared by the MD3 suites.
//!
//! The pointer drivers ([`press_pointer`], [`click_pointer`],
//! [`release_pointer`], [`click_pointer_no_press`]) and the generic
//! [`collect`] observer are plugin-agnostic: they live in
//! `bevy_ui_foundation::test_support` and are re-exported here so the
//! `common::click_pointer`-style paths keep working. Canonical pointer
//! semantics (mirroring the production picking backend) are established
//! there: the press first records `PickingInteraction::Pressed` on the
//! target, then drives the stock `PointerPress` → `PointerClick` →
//! `PointerRelease` pipeline, and the release records
//! `PickingInteraction::Hovered` again; [`click_pointer_no_press`] is
//! the variant that never mutates `PickingInteraction`.
//!
//! The `observe_*` helpers below stay here because they name MD3's own
//! semantic events.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::prelude::EntityEvent;

use bevy_ui_material::core::events::{
    Activate, DismissReason, Md3CarouselIndexChanged, Md3Dismissed, Md3MenuCancelled,
    Md3MenuOpened, Md3SelectionChanged, Md3TextChanged, Md3TextSubmitted, Md3Toggled,
};

// Re-exported so `input::click_pointer` (and through `mod.rs`,
// `common::click_pointer`) keep their historical paths.
#[allow(unused_imports)]
pub(crate) use bevy_ui_foundation::test_support::{
    click_pointer, click_pointer_no_press, collect, press_pointer, release_pointer,
};

/// Observes `Event` on `entity`, recording `extract(event)` for each firing.
fn collect_map<Event, Target>(
    app: &mut App,
    entity: Entity,
    extract: impl Fn(&Event) -> Target + Send + Sync + 'static,
) -> Arc<Mutex<Vec<Target>>>
where
    Event: EntityEvent,
    Target: Send + 'static,
{
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Event>| {
            sink.lock().expect("event log").push(extract(&event));
        });
    events
}

/// Observes and counts `Activate` events on one entity.
pub(crate) fn observe_activate(app: &mut App, entity: Entity) -> Arc<AtomicUsize> {
    let count = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&count);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |_: On<Activate>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });
    count
}

/// Observes `Md3Toggled` and records the new selected flag.
pub(crate) fn observe_toggled(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<bool>>> {
    collect_map(app, entity, |event: &Md3Toggled| event.selected)
}

/// Observes `Md3SelectionChanged` and records the new index.
pub(crate) fn observe_selection(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<usize>>> {
    collect_map(app, entity, |event: &Md3SelectionChanged| event.index)
}

/// Observes `Md3Dismissed` and records the reason.
pub(crate) fn observe_dismissed(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<DismissReason>>> {
    collect_map(app, entity, |event: &Md3Dismissed| event.reason)
}

/// Observes `Md3MenuOpened` and records the menu entity per firing.
pub(crate) fn observe_menu_opened(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<Entity>>> {
    collect_map(app, entity, |event: &Md3MenuOpened| event.entity)
}

/// Observes `Md3MenuCancelled` and records the menu entity per firing.
pub(crate) fn observe_menu_cancelled(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<Entity>>> {
    collect_map(app, entity, |event: &Md3MenuCancelled| event.entity)
}

/// Observes `Md3TextChanged` and records the complete value after each edit.
pub(crate) fn observe_text_changed(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<String>>> {
    collect_map(app, entity, |event: &Md3TextChanged| event.value.clone())
}

/// Observes `Md3TextSubmitted` and records submitted values.
pub(crate) fn observe_text_submitted(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<String>>> {
    collect_map(app, entity, |event: &Md3TextSubmitted| event.value.clone())
}

/// Observes `Md3CarouselIndexChanged` and records the new leading index.
pub(crate) fn observe_carousel_index_changed(
    app: &mut App,
    entity: Entity,
) -> Arc<Mutex<Vec<usize>>> {
    collect_map(app, entity, |event: &Md3CarouselIndexChanged| event.index)
}
