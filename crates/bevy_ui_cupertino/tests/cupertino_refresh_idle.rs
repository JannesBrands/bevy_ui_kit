//! Regression tests for issue #62: an idle Cupertino refresh control
//! must not mark its components changed on every frame.
//!
//! A probe system in `Last` (after `Update` writers) counts
//! `Changed` matches for the control state, the root and indicator
//! nodes, the indicator opacity, its activity state, and the tick
//! backgrounds/nodes. After every animation settles all counts must
//! be zero, while real pull/arm/done changes still land in the same
//! frame they are made.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use std::time::Duration;

use bevy::app::{App, Last};
use bevy::ecs::entity::Entity;
use bevy::ecs::query::{Changed, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, ResMut};
use bevy::prelude::MinimalPlugins;
use bevy::time::{Time, TimeUpdateStrategy, Virtual};
use bevy::ui::{BackgroundColor, Node, Val};
use bevy_ui_cupertino::{
    CupertinoActivityIndicatorState, CupertinoActivityTick, CupertinoFeedbackPlugin,
    CupertinoFoundationsPlugin, CupertinoRefreshControlState, CupertinoRefreshIndicator,
    CupertinoRefreshIndicatorMode, CupertinoSliverRefreshControl, CupertinoThemeData,
};
use bevy_ui_foundation::UiOpacity;

/// One frame of `Changed` counts across the refresh entities.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct IdleCounts {
    control: usize,
    root_node: usize,
    opacity: usize,
    activity: usize,
    indicator_node: usize,
    tick_bg: usize,
    tick_node: usize,
}

/// Per-frame probe results, filled by the probe running in `Last`.
#[derive(Resource, Default)]
struct IdleProbe {
    frames: Vec<IdleCounts>,
}

#[allow(clippy::too_many_arguments)]
fn probe_idle(
    mut probe: ResMut<IdleProbe>,
    control: Query<(), Changed<CupertinoRefreshControlState>>,
    root_node: Query<(), (With<CupertinoRefreshControlState>, Changed<Node>)>,
    opacity: Query<(), (With<CupertinoRefreshIndicator>, Changed<UiOpacity>)>,
    activity: Query<
        (),
        (
            With<CupertinoRefreshIndicator>,
            Changed<CupertinoActivityIndicatorState>,
        ),
    >,
    indicator_node: Query<(), (With<CupertinoRefreshIndicator>, Changed<Node>)>,
    tick_bg: Query<(), (With<CupertinoActivityTick>, Changed<BackgroundColor>)>,
    tick_node: Query<(), (With<CupertinoActivityTick>, Changed<Node>)>,
) {
    probe.frames.push(IdleCounts {
        control: control.iter().count(),
        root_node: root_node.iter().count(),
        opacity: opacity.iter().count(),
        activity: activity.iter().count(),
        indicator_node: indicator_node.iter().count(),
        tick_bg: tick_bg.iter().count(),
        tick_node: tick_node.iter().count(),
    });
}

/// Builds the feedback app with a manual clock primed against the
/// empty world, mirroring the text-inputs/feedback harness.
fn refresh_test_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(CupertinoFoundationsPlugin);
    app.add_plugins(CupertinoFeedbackPlugin);
    app.insert_resource(IdleProbe::default());
    app.add_systems(Last, probe_idle);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    app.update();
    app
}

/// Advances the manual clock by one frame of `delta`.
fn tick(app: &mut App, delta: Duration) {
    *app.world_mut().resource_mut::<TimeUpdateStrategy>() =
        TimeUpdateStrategy::ManualDuration(delta);
    app.update();
}

/// Spawns a refresh control under a plain parent node and returns
/// `(root, indicator)`.
fn spawn_refresh(app: &mut App) -> (Entity, Entity) {
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let mut commands = app.world_mut().commands();
    let parent = commands.spawn(Node::default()).id();
    let root = CupertinoSliverRefreshControl::new().spawn(&mut commands, parent, &theme);
    app.world_mut().flush();
    let world = app.world_mut();
    let mut query = world.query_filtered::<Entity, With<CupertinoRefreshIndicator>>();
    let indicator = query.iter(world).next().expect("refresh indicator spawned");
    (root, indicator)
}

fn clear_probe(app: &mut App) {
    app.world_mut().resource_mut::<IdleProbe>().frames.clear();
}

/// Asserts every recorded frame since the last clear was idle.
fn assert_idle(app: &App, context: &str) {
    let frames = app.world().resource::<IdleProbe>().frames.clone();
    assert!(!frames.is_empty(), "{context}: probe must run");
    for (frame, counts) in frames.iter().enumerate() {
        assert_eq!(
            *counts,
            IdleCounts::default(),
            "{context}: idle frame {frame} marked refresh components changed"
        );
    }
}

fn control_state(app: &App, root: Entity) -> CupertinoRefreshControlState {
    app.world()
        .get::<CupertinoRefreshControlState>(root)
        .expect("refresh control state")
        .clone()
}

fn activity_state(app: &App, indicator: Entity) -> CupertinoActivityIndicatorState {
    app.world()
        .get::<CupertinoActivityIndicatorState>(indicator)
        .expect("activity state")
        .clone()
}

fn opacity_of(app: &App, indicator: Entity) -> f32 {
    app.world()
        .get::<UiOpacity>(indicator)
        .expect("indicator opacity")
        .0
}

fn pull(app: &mut App, root: Entity, extent: f32) {
    app.world_mut()
        .entity_mut(root)
        .get_mut::<CupertinoRefreshControlState>()
        .expect("refresh control state")
        .pull(root, extent);
}

#[test]
fn idle_inactive_refresh_marks_nothing_changed() {
    let mut app = refresh_test_app();
    let (_root, _indicator) = spawn_refresh(&mut app);

    // Let spawn-time writes settle, then watch idle frames only.
    for _ in 0..6 {
        tick(&mut app, Duration::from_millis(16));
    }
    clear_probe(&mut app);
    for _ in 0..6 {
        tick(&mut app, Duration::from_millis(16));
    }
    assert_idle(&app, "inactive refresh");
}

#[test]
fn held_drag_lands_same_frame_then_marks_nothing() {
    let mut app = refresh_test_app();
    let (root, indicator) = spawn_refresh(&mut app);
    for _ in 0..4 {
        tick(&mut app, Duration::from_millis(16));
    }

    // A 17.5 dp pull is determinate progress 0.175; the drag opacity
    // interval maps it through ease-in-out at its midpoint (0.5).
    pull(&mut app, root, 17.5);
    tick(&mut app, Duration::from_millis(16));
    let activity = activity_state(&app, indicator);
    assert!((activity.progress - 0.175).abs() < 1e-4);
    assert!(!activity.animating);
    assert!((opacity_of(&app, indicator) - 0.5).abs() < 1e-3);
    assert_eq!(
        app.world().get::<Node>(root).expect("root node").height,
        Val::Px(17.5)
    );

    // Holding the same pull steady is not a change: repeated frames
    // with identical inputs must stay silent.
    clear_probe(&mut app);
    for _ in 0..4 {
        tick(&mut app, Duration::from_millis(16));
    }
    assert_idle(&app, "held drag");
}

#[test]
fn arm_refresh_done_changes_land_and_settled_frames_mark_nothing() {
    let mut app = refresh_test_app();
    let (root, indicator) = spawn_refresh(&mut app);
    for _ in 0..4 {
        tick(&mut app, Duration::from_millis(16));
    }

    // Crossing the threshold arms the spinner in the same frame.
    pull(&mut app, root, 120.0);
    tick(&mut app, Duration::from_millis(16));
    assert_eq!(
        control_state(&app, root).mode,
        CupertinoRefreshIndicatorMode::Armed
    );
    let activity = activity_state(&app, indicator);
    assert!(activity.animating);
    assert_eq!(activity.progress, 1.0);
    assert_eq!(opacity_of(&app, indicator), 1.0);
    assert_eq!(
        app.world().get::<Node>(root).expect("root node").height,
        Val::Px(60.0)
    );

    // Release holds the refresh extent; completing it retracts under
    // the spring until the control settles inactive.
    app.world_mut()
        .entity_mut(root)
        .get_mut::<CupertinoRefreshControlState>()
        .expect("refresh control state")
        .release();
    tick(&mut app, Duration::from_millis(16));
    assert_eq!(
        control_state(&app, root).mode,
        CupertinoRefreshIndicatorMode::Refresh
    );
    app.world_mut()
        .entity_mut(root)
        .get_mut::<CupertinoRefreshControlState>()
        .expect("refresh control state")
        .complete();
    for _ in 0..30 {
        tick(&mut app, Duration::from_millis(100));
        if control_state(&app, root).mode == CupertinoRefreshIndicatorMode::Inactive {
            break;
        }
    }
    assert_eq!(
        control_state(&app, root).mode,
        CupertinoRefreshIndicatorMode::Inactive
    );
    assert_eq!(opacity_of(&app, indicator), 0.0);
    assert_eq!(
        app.world().get::<Node>(root).expect("root node").height,
        Val::Px(0.0)
    );

    // Once settled, idle frames must be silent again.
    clear_probe(&mut app);
    for _ in 0..6 {
        tick(&mut app, Duration::from_millis(16));
    }
    assert_idle(&app, "settled after done");
}
