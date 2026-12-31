//! Regression tests for issue #370: idle progress indicators and
//! snackbar timers must not mark their state changed every frame.
//! A probe in `Last` counts `Changed` marks over 60 idle frames;
//! behaviour cases (indeterminate still moves, queue timer expires
//! and advances the FIFO, standalone timer expires) must keep working.

use std::time::Duration;

use bevy::app::{App, Last, Update};
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::query::Changed;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, Res, ResMut};
use bevy::prelude::{Entity, MinimalPlugins};
use bevy::time::TimeUpdateStrategy;

use bevy_ui_material::components::communication::feedback::Md3StandaloneSnackbar;
use bevy_ui_material::components::communication::{
    Md3ProgressKind, Md3ProgressShape, Md3ProgressState, Md3Snackbar, Md3SnackbarEntry,
    Md3SnackbarQueue, Md3SnackbarTransition, advance_progress_indicators_system,
    advance_snackbar_queue_system, advance_standalone_snackbar_timers_system,
};

/// Per-test `Changed` tallies collected by the probe system.
#[derive(Resource, Default)]
struct Marked {
    progress: usize,
    queue: usize,
    standalone: usize,
}

fn probe(
    progress: Query<(), Changed<Md3ProgressState>>,
    queue: Res<Md3SnackbarQueue>,
    standalone: Query<(), Changed<Md3SnackbarEntry>>,
    mut marked: ResMut<Marked>,
) {
    marked.progress += progress.iter().count();
    marked.queue += usize::from(queue.is_changed());
    marked.standalone += standalone.iter().count();
}

fn idle_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            16,
        )))
        .init_resource::<Md3SnackbarQueue>()
        .init_resource::<Marked>()
        .add_systems(
            Update,
            (
                advance_progress_indicators_system,
                advance_snackbar_queue_system,
                advance_standalone_snackbar_timers_system,
            ),
        )
        .add_systems(Last, probe);
    app
}

/// Runs warm-up frames (spawn/push marks settle), zeroes the tallies,
/// then runs `frames` more and returns them.
fn idle_marks(app: &mut App, frames: usize) -> (usize, usize, usize) {
    for _ in 0..5 {
        app.update();
    }
    *app.world_mut().resource_mut::<Marked>() = Marked::default();
    for _ in 0..frames {
        app.update();
    }
    let marked = app.world().resource::<Marked>();
    (marked.progress, marked.queue, marked.standalone)
}

fn entry_of(snackbar: Md3Snackbar) -> Md3SnackbarEntry {
    let mut queue = Md3SnackbarQueue::default();
    let _ = queue.push(snackbar);
    queue.current().expect("pushed entry").clone()
}

fn spawn_standalone(app: &mut App, entry: Md3SnackbarEntry) -> Entity {
    app.world_mut()
        .spawn((
            entry,
            Md3SnackbarTransition {
                enter: 1.0,
                ..Default::default()
            },
            Md3StandaloneSnackbar,
        ))
        .id()
}

#[test]
fn a_determinate_progress_indicator_at_rest_is_not_marked() {
    let mut app = idle_app();
    app.world_mut().spawn(Md3ProgressState::new(
        Md3ProgressShape::Linear,
        Md3ProgressKind::Determinate(0.4),
    ));
    assert_eq!(idle_marks(&mut app, 60).0, 0);
}

#[test]
fn an_indeterminate_progress_indicator_still_moves() {
    let mut app = idle_app();
    let entity = app
        .world_mut()
        .spawn(Md3ProgressState::new(
            Md3ProgressShape::Linear,
            Md3ProgressKind::Indeterminate,
        ))
        .id();
    assert_eq!(idle_marks(&mut app, 60).0, 60);
    let phase = app
        .world()
        .get::<Md3ProgressState>(entity)
        .expect("progress state")
        .phase;
    assert!(phase > 0.0, "indeterminate phase advanced, got {phase}");
}

#[test]
fn an_empty_snackbar_queue_is_not_marked() {
    assert_eq!(idle_marks(&mut idle_app(), 60).1, 0);
}

#[test]
fn a_persistent_snackbar_does_not_mark_the_queue() {
    let mut app = idle_app();
    let id = app
        .world_mut()
        .resource_mut::<Md3SnackbarQueue>()
        .push(Md3Snackbar::new("Offline").persistent());
    assert_eq!(idle_marks(&mut app, 60).1, 0);
    let queue = app.world().resource::<Md3SnackbarQueue>();
    assert_eq!(queue.current().expect("front entry").id, id);
}

#[test]
fn a_timed_queue_entry_expires_and_the_queue_advances() {
    let mut app = idle_app();
    let mut queue = app.world_mut().resource_mut::<Md3SnackbarQueue>();
    let first = queue.push(Md3Snackbar::new("First").with_duration(0.05));
    let second = queue.push(Md3Snackbar::new("Second").persistent());
    assert_ne!(first, second);

    // The running timer marks the queue while it advances, then the
    // front entry expires and the persistent second entry takes over.
    let mut expired = false;
    for _ in 0..20 {
        app.update();
        if app
            .world()
            .resource::<Md3SnackbarQueue>()
            .current()
            .is_some_and(|entry| entry.id == second)
        {
            expired = true;
            break;
        }
    }
    assert!(expired, "queue advanced to the second entry after expiry");
    assert!(
        app.world().resource::<Marked>().queue > 0,
        "running timer marked the queue while advancing"
    );

    // Once the persistent entry is front, idle frames are silent again.
    assert_eq!(idle_marks(&mut app, 60).1, 0);
    let queue = app.world().resource::<Md3SnackbarQueue>();
    assert_eq!(queue.current().expect("front entry").id, second);
    assert_eq!(queue.len(), 1);
}

#[test]
fn a_persistent_standalone_snackbar_is_not_marked_and_never_expires() {
    let mut app = idle_app();
    let entity = spawn_standalone(&mut app, entry_of(Md3Snackbar::new("Offline").persistent()));
    assert_eq!(idle_marks(&mut app, 60).2, 0);
    let entry = app
        .world()
        .get::<Md3SnackbarEntry>(entity)
        .expect("standalone entry");
    assert_eq!(entry.elapsed_secs, 0.0);
}

#[test]
fn a_timed_standalone_snackbar_expires() {
    let mut app = idle_app();
    let entity = spawn_standalone(
        &mut app,
        entry_of(Md3Snackbar::new("Timed").with_duration(0.05)),
    );
    let marks = idle_marks(&mut app, 10).2;
    assert!(marks > 0, "running standalone timer marked its entry");
    let entry = app
        .world()
        .get::<Md3SnackbarEntry>(entity)
        .expect("standalone entry");
    assert!(
        entry.elapsed_secs >= 0.05,
        "standalone timer ran to expiry, elapsed {}",
        entry.elapsed_secs
    );
    assert!(entry.is_expired());
}
