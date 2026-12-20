//! Headless tests for WP-17 reactive bindings: registration idempotence,
//! spawn-root preservation, dispose callbacks, and `Changed<Binding>` cuts.

#![allow(clippy::unwrap_used, clippy::similar_names, clippy::str_to_string)]

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use bevy::app::App;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::resource::Resource;
use bevy::ui::{Node, widget::Text};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::reactive::{ReactiveBuilder, ReactiveEffect, ReactiveOutput};

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

#[derive(Resource, Default, Debug)]
struct DemoCounter {
    count: usize,
}

fn reactive_test_app() -> App {
    let mut app = common::test_app();
    let _ = app
        .init_resource::<DemoCounter>()
        .register_reactive_resource::<DemoCounter>()
        .register_keyed_list::<u32, DemoCounter>();
    app
}

#[test]
fn reactive_registration_is_idempotent() {
    let mut app = reactive_test_app();
    let _ = app
        .register_reactive_resource::<DemoCounter>()
        .register_reactive_resource::<DemoCounter>()
        .register_keyed_list::<u32, DemoCounter>()
        .register_keyed_list::<u32, DemoCounter>();

    let runs = Arc::new(AtomicU32::new(0));
    {
        let mut commands = app.world_mut().commands();
        let counter = Arc::clone(&runs);
        commands.spawn(ReactiveEffect::<DemoCounter>::new(
            move |_state, _commands, _entity| {
                counter.fetch_add(1, Ordering::SeqCst);
            },
        ));
        app.world_mut().flush();
    }
    app.update();
    assert_eq!(
        runs.load(Ordering::SeqCst),
        1,
        "triple registration still runs the effect once on add"
    );

    app.world_mut().resource_mut::<DemoCounter>().count = 5;
    app.update();
    assert_eq!(
        runs.load(Ordering::SeqCst),
        2,
        "and exactly once per resource change"
    );
}

#[test]
fn reactive_builder_spawn_replaces_only_the_previous_root() {
    let mut app = reactive_test_app();
    app.world_mut().resource_mut::<DemoCounter>().count = 1;

    let binding = {
        let mut commands = app.world_mut().commands();
        let entity = commands
            .spawn((
                Node::default(),
                ReactiveBuilder::<DemoCounter>::new(|state, _previous| {
                    ReactiveOutput::spawn(UiText::new(format!("Count: {}", state.count)))
                }),
            ))
            .id();
        app.world_mut().flush();
        entity
    };

    app.update();
    let first_root = app
        .world()
        .entity(binding)
        .get::<Children>()
        .unwrap()
        .iter()
        .copied()
        .next()
        .unwrap();
    assert_eq!(
        app.world().entity(first_root).get::<Text>().unwrap().0,
        "Count: 1"
    );

    let sibling = {
        let mut commands = app.world_mut().commands();
        let sibling = commands.spawn((Node::default(), ChildOf(binding))).id();
        app.world_mut().flush();
        sibling
    };
    assert_eq!(
        app.world().entity(binding).get::<Children>().unwrap().len(),
        2
    );

    app.world_mut().resource_mut::<DemoCounter>().count = 2;
    app.update();

    assert!(
        app.world().get_entity(first_root).is_err(),
        "the previous spawned root is replaced"
    );
    assert!(
        app.world().get_entity(sibling).is_ok(),
        "the host-added sibling survives the spawn pass"
    );
    let children: Vec<_> = app
        .world()
        .entity(binding)
        .get::<Children>()
        .unwrap()
        .iter()
        .copied()
        .collect();
    assert_eq!(children.len(), 2, "new root + preserved sibling");
    assert!(children.contains(&sibling));
    let new_root = children
        .iter()
        .copied()
        .find(|entity| *entity != sibling)
        .unwrap();
    assert_eq!(
        app.world().entity(new_root).get::<Text>().unwrap().0,
        "Count: 2"
    );
}

#[test]
fn reactive_dispose_callbacks_run_once_on_remove_and_despawn() {
    let mut app = reactive_test_app();
    let effect_disposed = Arc::new(Mutex::new(Vec::new()));
    let builder_disposed = Arc::new(Mutex::new(Vec::new()));

    let (effect_entity, builder_entity) = {
        let mut commands = app.world_mut().commands();
        let seen = Arc::clone(&effect_disposed);
        let effect = commands
            .spawn(
                ReactiveEffect::<DemoCounter>::new(|_state, _commands, _entity| {})
                    .with_on_dispose(move |entity| seen.lock().unwrap().push(entity)),
            )
            .id();
        let seen = Arc::clone(&builder_disposed);
        let builder = commands
            .spawn((
                Node::default(),
                ReactiveBuilder::<DemoCounter>::new(|_state, _previous| ReactiveOutput::Keep)
                    .with_on_dispose(move |entity| seen.lock().unwrap().push(entity)),
            ))
            .id();
        app.world_mut().flush();
        (effect, builder)
    };

    app.update();
    assert!(effect_disposed.lock().unwrap().is_empty());
    assert!(builder_disposed.lock().unwrap().is_empty());

    app.world_mut()
        .entity_mut(effect_entity)
        .remove::<ReactiveEffect<DemoCounter>>();
    assert_eq!(*effect_disposed.lock().unwrap(), vec![effect_entity]);

    app.world_mut().entity_mut(builder_entity).despawn();
    assert_eq!(*builder_disposed.lock().unwrap(), vec![builder_entity]);

    app.world_mut().entity_mut(effect_entity).despawn();
    assert_eq!(*effect_disposed.lock().unwrap(), vec![effect_entity]);
}

#[test]
fn reactive_changed_binding_reruns_without_a_resource_change() {
    let mut app = reactive_test_app();
    let text_entity = {
        let mut commands = app.world_mut().commands();
        let entity = commands
            .spawn((
                Text::new(""),
                ReactiveText::<DemoCounter>::new(|_state| "Original".to_string()),
            ))
            .id();
        app.world_mut().flush();
        entity
    };

    app.update();
    assert_eq!(
        app.world().entity(text_entity).get::<Text>().unwrap().0,
        "Original"
    );
    app.update();
    assert_eq!(
        app.world().entity(text_entity).get::<Text>().unwrap().0,
        "Original",
        "idle frames keep the settled binding untouched"
    );

    *app.world_mut()
        .entity_mut(text_entity)
        .get_mut::<ReactiveText<DemoCounter>>()
        .unwrap() = ReactiveText::new(|_state| "Changed".to_string());
    app.update();
    assert_eq!(
        app.world().entity(text_entity).get::<Text>().unwrap().0,
        "Changed",
        "a changed binding re-renders without a resource change"
    );
}
