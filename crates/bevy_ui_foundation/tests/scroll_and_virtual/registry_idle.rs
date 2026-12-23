//! Issue #59: `sync_scroll_controller_registry_system` must not
//! allocate or mark [`ScrollControllerRegistry`] changed on idle
//! frames, even with two or more controllers registered. Real
//! membership changes (id swap, removal, despawn, late registry)
//! must still reconcile on the next frame.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::excessive_precision,
    clippy::suboptimal_flops,
    clippy::doc_markdown,
    clippy::field_reassign_with_default,
    clippy::items_after_statements,
    clippy::explicit_iter_loop,
    clippy::too_many_lines,
    clippy::redundant_clone,
    clippy::assert_is_empty
)]

use bevy::app::{App, Last};
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::query::Changed;
use bevy::ecs::system::{Query, Res};
use bevy::math::Vec2;
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::{
    ControllerId, ScrollControllerMembership, ScrollControllerRegistry, ScrollToController,
};
use std::sync::{Arc, Mutex};

use super::common::{scroll_test_app, tick};

/// Per-frame probe results: `(registry_changed, membership_changed_count)`.
type ProbeLog = Arc<Mutex<Vec<(bool, usize)>>>;

fn install_probe(app: &mut App) -> ProbeLog {
    let log: ProbeLog = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&log);
    app.add_systems(
        Last,
        move |registry: Res<ScrollControllerRegistry>,
              changed: Query<(), Changed<ScrollControllerMembership>>| {
            let membership_changed = changed.iter().count();
            sink.lock()
                .expect("probe log")
                .push((registry.is_changed(), membership_changed));
        },
    );
    log
}

fn probe_frames(log: &ProbeLog) -> Vec<(bool, usize)> {
    log.lock().expect("probe log").clone()
}

fn clear_probe(log: &ProbeLog) {
    log.lock().expect("probe log").clear();
}

fn spawn_view(app: &mut App, controller: &str) -> bevy::ecs::entity::Entity {
    let mut commands = app.world_mut().commands();
    let entity = ScrollView::vertical()
        .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
        .controller(controller)
        .spawn_into(&mut commands, None);
    app.world_mut().flush();
    entity
}

fn offset_y(app: &App, entity: bevy::ecs::entity::Entity) -> f32 {
    app.world()
        .entity(entity)
        .get::<ScrollViewState>()
        .expect("scroll view state")
        .offset
        .y
}

#[test]
fn idle_frames_do_not_mark_registry_changed_with_two_controllers() {
    // Issue #59: with controllers "a" and "b" both registered, the
    // old steady-state check (`any(id != own)`) was always true, so
    // every view took the allocating slow path and the registry was
    // marked changed every frame. Two views share "a" (the
    // two-views-one-id case) plus one under "b".
    let mut app = scroll_test_app();
    let log = install_probe(&mut app);
    let a_first = spawn_view(&mut app, "a");
    let a_second = spawn_view(&mut app, "a");
    let b_view = spawn_view(&mut app, "b");
    for _ in 0..3 {
        tick(&mut app, 0.01);
    }
    let registry = app.world().resource::<ScrollControllerRegistry>();
    assert_eq!(
        registry.controller_count(),
        2,
        "both controllers registered"
    );
    assert_eq!(
        registry.clients(&ControllerId::new("a")),
        [a_first, a_second]
    );
    assert_eq!(registry.clients(&ControllerId::new("b")), [b_view]);

    clear_probe(&log);
    for _ in 0..30 {
        tick(&mut app, 0.01);
    }
    let frames = probe_frames(&log);
    assert_eq!(frames.len(), 30, "probe observed every idle frame");
    let registry_changes = frames.iter().filter(|(changed, _)| *changed).count();
    let membership_changes: usize = frames.iter().map(|(_, count)| *count).sum();
    assert_eq!(
        registry_changes, 0,
        "idle frames must not mark the registry changed, got {registry_changes}/30"
    );
    assert_eq!(
        membership_changes, 0,
        "idle frames must not mark memberships changed"
    );

    // Registrations survived the idle stretch: fan-out still drives
    // only the "b" view.
    app.world_mut().write_message(ScrollToController::jump(
        ControllerId::new("b"),
        Vec2::new(0.0, 250.0),
    ));
    tick(&mut app, 0.01);
    assert_eq!(offset_y(&app, b_view), 250.0, "'b' view jumped");
    assert_eq!(offset_y(&app, a_first), 0.0, "'a' views untouched");
    assert_eq!(offset_y(&app, a_second), 0.0, "'a' views untouched");
}

#[test]
fn membership_id_change_reconciles_next_frame_then_settles_idle() {
    let mut app = scroll_test_app();
    let log = install_probe(&mut app);
    let root = spawn_view(&mut app, "main");
    let other_view = spawn_view(&mut app, "other");
    for _ in 0..3 {
        tick(&mut app, 0.01);
    }

    app.world_mut()
        .entity_mut(root)
        .insert(ScrollControllerMembership::new("other"));
    clear_probe(&log);
    tick(&mut app, 0.01);
    let registry = app.world().resource::<ScrollControllerRegistry>();
    assert!(
        !registry.has_clients(&ControllerId::new("main")),
        "old id dropped"
    );
    assert_eq!(
        registry.clients(&ControllerId::new("other")),
        [other_view, root],
        "new id owns the moved view"
    );
    assert!(
        probe_frames(&log).iter().any(|(changed, _)| *changed),
        "a real membership change marks the registry changed"
    );

    clear_probe(&log);
    for _ in 0..10 {
        tick(&mut app, 0.01);
    }
    assert!(
        probe_frames(&log).iter().all(|(changed, _)| !*changed),
        "registry settles idle after the change"
    );
}

#[test]
fn membership_removal_and_despawn_unregister_then_settle_idle() {
    let mut app = scroll_test_app();
    let log = install_probe(&mut app);
    let kept = spawn_view(&mut app, "a");
    let removed = spawn_view(&mut app, "a");
    let despawned = spawn_view(&mut app, "b");
    for _ in 0..3 {
        tick(&mut app, 0.01);
    }

    app.world_mut()
        .entity_mut(removed)
        .remove::<ScrollControllerMembership>();
    tick(&mut app, 0.01);
    assert_eq!(
        app.world()
            .resource::<ScrollControllerRegistry>()
            .clients(&ControllerId::new("a")),
        [kept],
        "removed membership unregisters next frame"
    );

    app.world_mut().despawn(despawned);
    tick(&mut app, 0.01);
    assert!(
        !app.world()
            .resource::<ScrollControllerRegistry>()
            .has_clients(&ControllerId::new("b")),
        "despawned view unregisters next frame"
    );

    clear_probe(&log);
    for _ in 0..10 {
        tick(&mut app, 0.01);
    }
    assert!(
        probe_frames(&log).iter().all(|(changed, _)| !*changed),
        "registry settles idle after removal and despawn"
    );
}

#[test]
fn views_register_when_registry_resource_appears_later() {
    // Views spawned while no registry resource exists must still
    // register once it is inserted (a `Changed`-only filter would
    // miss them: their membership ticks predate the system's
    // last run).
    let mut app = scroll_test_app();
    let first = spawn_view(&mut app, "a");
    let second = spawn_view(&mut app, "b");
    app.world_mut()
        .remove_resource::<ScrollControllerRegistry>();
    tick(&mut app, 0.01);

    app.world_mut()
        .insert_resource(ScrollControllerRegistry::new());
    tick(&mut app, 0.01);
    let registry = app.world().resource::<ScrollControllerRegistry>();
    assert_eq!(registry.clients(&ControllerId::new("a")), [first]);
    assert_eq!(registry.clients(&ControllerId::new("b")), [second]);
}
