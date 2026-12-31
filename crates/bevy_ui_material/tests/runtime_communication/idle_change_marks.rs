//! Regression tests for issue #370: idle progress indicators and
//! snackbar timers must not mark their state changed every frame.
//! A probe in `Last` counts `Changed` marks over 60 idle frames;
//! behaviour cases (indeterminate still moves, queue timer expires
//! and advances the FIFO, standalone timer expires) must keep working.

use std::time::Duration;

use bevy::app::{App, Last, Update};
use bevy::color::Color;
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::query::Changed;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, Res, ResMut};
use bevy::math::Vec2;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{BackgroundColor, ComputedNode, Entity, MinimalPlugins, Node};
use bevy::time::TimeUpdateStrategy;
use bevy::ui::{UiTransform, Val};

use bevy_ui_material::components::communication::avatar::{
    Md3CircleAvatarState, Md3CircleAvatarTransition, advance_avatar_transitions_system,
};
use bevy_ui_material::components::communication::banner::{
    Md3BannerClipContent, Md3BannerTransition, advance_banner_transitions_system,
    sync_banner_transition_nodes_system,
};
use bevy_ui_material::components::communication::feedback::Md3StandaloneSnackbar;
use bevy_ui_material::components::communication::feedback::advance_snackbar_transitions_system;
use bevy_ui_material::components::communication::{
    Md3CommunicationPlugin, Md3ProgressKind, Md3ProgressShape, Md3ProgressState, Md3Snackbar,
    Md3SnackbarEntry, Md3SnackbarQueue, Md3SnackbarTransition, Md3TooltipState,
    advance_progress_indicators_system, advance_snackbar_queue_system,
    advance_standalone_snackbar_timers_system,
};

/// Per-test `Changed` tallies collected by the probe system.
#[derive(Resource, Default, Clone)]
struct Marked {
    progress: usize,
    queue: usize,
    standalone: usize,
    banner: usize,
    snackbar_transition: usize,
    avatar_transition: usize,
    tooltip: usize,
    node: usize,
    background: usize,
}

fn probe(
    progress: Query<(), Changed<Md3ProgressState>>,
    queue: Res<Md3SnackbarQueue>,
    standalone: Query<(), Changed<Md3SnackbarEntry>>,
    banner: Query<(), Changed<Md3BannerTransition>>,
    snackbar_transition: Query<(), Changed<Md3SnackbarTransition>>,
    avatar_transition: Query<(), Changed<Md3CircleAvatarTransition>>,
    tooltip: Query<(), Changed<Md3TooltipState>>,
    node: Query<(), Changed<Node>>,
    background: Query<(), Changed<BackgroundColor>>,
    mut marked: ResMut<Marked>,
) {
    marked.progress += progress.iter().count();
    marked.queue += usize::from(queue.is_changed());
    marked.standalone += standalone.iter().count();
    marked.banner += banner.iter().count();
    marked.snackbar_transition += snackbar_transition.iter().count();
    marked.avatar_transition += avatar_transition.iter().count();
    marked.tooltip += tooltip.iter().count();
    marked.node += node.iter().count();
    marked.background += background.iter().count();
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

// --- Second group (issue #370 follow-up): the other transition/drive
// systems of the communication module, measured on resting instances.

/// Minimal app registering exactly one extra `Update` system.
fn single_system_app(register: impl FnOnce(&mut App)) -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            16,
        )))
        .init_resource::<Md3SnackbarQueue>()
        .init_resource::<Marked>()
        .add_systems(Last, probe);
    register(&mut app);
    app
}

/// Warms up `warmup` frames (animations settle, spawn marks clear),
/// zeroes the tallies, then counts over `frames` idle frames.
fn settled_marks(app: &mut App, warmup: usize, frames: usize) -> Marked {
    for _ in 0..warmup {
        app.update();
    }
    *app.world_mut().resource_mut::<Marked>() = Marked::default();
    for _ in 0..frames {
        app.update();
    }
    app.world().resource::<Marked>().clone()
}

fn reset_marks(app: &mut App) {
    *app.world_mut().resource_mut::<Marked>() = Marked::default();
}

#[test]
fn a_settled_banner_transition_is_not_marked() {
    let mut app = single_system_app(|app| {
        app.add_systems(Update, advance_banner_transitions_system);
    });
    let entity = app.world_mut().spawn(Md3BannerTransition::default()).id();
    // Default starts at enter 0 and animates to shown (~250 ms);
    // 40 warm-up frames (640 ms) settle it, then idle must be silent.
    let marks = settled_marks(&mut app, 40, 60);
    assert_eq!(marks.banner, 0);
    #[allow(deprecated)]
    let enter = app
        .world()
        .get::<Md3BannerTransition>(entity)
        .expect("banner transition")
        .enter;
    assert!(
        (enter - 1.0).abs() < 1e-4,
        "banner settled shown, enter {enter}"
    );
}

#[test]
fn a_banner_transition_still_animates_and_marks_while_moving() {
    let mut app = single_system_app(|app| {
        app.add_systems(Update, advance_banner_transitions_system);
    });
    let entity = app.world_mut().spawn(Md3BannerTransition::default()).id();
    reset_marks(&mut app);
    for _ in 0..3 {
        app.update();
    }
    assert!(
        app.world().resource::<Marked>().banner > 0,
        "moving banner marks changed"
    );
    for _ in 0..40 {
        app.update();
    }
    #[allow(deprecated)]
    let enter = app
        .world()
        .get::<Md3BannerTransition>(entity)
        .expect("banner transition")
        .enter;
    assert!(
        (enter - 1.0).abs() < 1e-4,
        "banner entrance completed, enter {enter}"
    );
}

#[test]
fn a_completed_snackbar_transition_is_not_marked() {
    let mut app = single_system_app(|app| {
        app.add_systems(Update, advance_snackbar_transitions_system);
    });
    app.world_mut().spawn(Md3SnackbarTransition {
        enter: 1.0,
        ..Default::default()
    });
    assert_eq!(settled_marks(&mut app, 5, 60).snackbar_transition, 0);
}

#[test]
fn a_snackbar_transition_still_animates_and_marks_while_moving() {
    let mut app = single_system_app(|app| {
        app.add_systems(Update, advance_snackbar_transitions_system);
    });
    let entity = app.world_mut().spawn(Md3SnackbarTransition::default()).id();
    reset_marks(&mut app);
    for _ in 0..3 {
        app.update();
    }
    assert!(
        app.world().resource::<Marked>().snackbar_transition > 0,
        "entering snackbar marks changed"
    );
    for _ in 0..40 {
        app.update();
    }
    let transition = app
        .world()
        .get::<Md3SnackbarTransition>(entity)
        .expect("snackbar transition");
    assert!(
        (transition.enter - 1.0).abs() < 1e-4,
        "snackbar entrance completed, enter {}",
        transition.enter
    );
}

#[test]
fn a_resting_avatar_transition_is_not_marked() {
    let mut app = single_system_app(|app| {
        app.add_systems(Update, advance_avatar_transitions_system);
    });
    let background = Color::srgb(0.25, 0.5, 0.75);
    app.world_mut().spawn((
        Md3CircleAvatarState {
            initials: Some("AB".to_owned()),
            min_diameter_dp: 40.0,
            max_diameter_dp: Some(40.0),
            label: None,
            background_color: Some(background),
            foreground_color: None,
        },
        Md3CircleAvatarTransition::resting(40.0, background),
        Node::default(),
        BackgroundColor(background),
    ));
    let marks = settled_marks(&mut app, 5, 60);
    assert_eq!(marks.avatar_transition, 0);
    assert_eq!(marks.node, 0);
    assert_eq!(marks.background, 0);
}

#[test]
fn an_avatar_target_change_still_lerps_and_marks() {
    let mut app = single_system_app(|app| {
        app.add_systems(Update, advance_avatar_transitions_system);
    });
    let background = Color::srgb(0.25, 0.5, 0.75);
    let entity = app
        .world_mut()
        .spawn((
            Md3CircleAvatarState {
                initials: Some("AB".to_owned()),
                min_diameter_dp: 40.0,
                max_diameter_dp: Some(40.0),
                label: None,
                background_color: Some(background),
                foreground_color: None,
            },
            Md3CircleAvatarTransition::resting(40.0, background),
            Node::default(),
            BackgroundColor(background),
        ))
        .id();
    for _ in 0..5 {
        app.update();
    }
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<Md3CircleAvatarState>()
        .expect("avatar state")
        .min_diameter_dp = 80.0;
    reset_marks(&mut app);
    for _ in 0..3 {
        app.update();
    }
    assert!(
        app.world().resource::<Marked>().avatar_transition > 0,
        "avatar lerp marks changed while moving"
    );
    for _ in 0..40 {
        app.update();
    }
    let transition = app
        .world()
        .get::<Md3CircleAvatarTransition>(entity)
        .expect("avatar transition");
    assert!(
        (transition.displayed_diameter_dp - 80.0).abs() < 1e-3,
        "avatar settled at new diameter, got {}",
        transition.displayed_diameter_dp
    );
    let node = app.world().get::<Node>(entity).expect("avatar node");
    assert_eq!(node.width, Val::Px(80.0));
    // Settled again: further idle frames are silent.
    assert_eq!(settled_marks(&mut app, 2, 60).avatar_transition, 0);
}

#[test]
fn a_resting_tooltip_state_is_not_marked() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            16,
        )))
        .add_plugins(Md3CommunicationPlugin)
        .init_resource::<Marked>()
        .add_systems(Last, probe);
    app.world_mut().spawn(Md3TooltipState::default());
    assert_eq!(settled_marks(&mut app, 5, 60).tooltip, 0);
}

#[test]
fn a_tooltip_long_press_still_shows_and_hides() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            16,
        )))
        .add_plugins(Md3CommunicationPlugin)
        .init_resource::<Marked>()
        .add_systems(Last, probe);
    let state = Md3TooltipState {
        long_press_delay_secs: 0.05,
        show_duration_secs: 0.05,
        ..Default::default()
    };
    let entity = app
        .world_mut()
        .spawn((state, PickingInteraction::Pressed))
        .id();
    reset_marks(&mut app);
    let mut shown = false;
    for _ in 0..30 {
        app.update();
        if app
            .world()
            .get::<Md3TooltipState>(entity)
            .is_some_and(Md3TooltipState::is_visible)
        {
            shown = true;
            break;
        }
    }
    assert!(shown, "long press showed the tooltip");
    assert!(
        app.world().resource::<Marked>().tooltip > 0,
        "tooltip marked changed while showing"
    );
    app.world_mut()
        .entity_mut(entity)
        .insert(PickingInteraction::None);
    for _ in 0..60 {
        app.update();
    }
    let state = app
        .world()
        .get::<Md3TooltipState>(entity)
        .expect("tooltip state");
    assert!(!state.is_visible(), "tooltip hid after release + hold");
    assert!(
        state.fade.abs() < 1e-4,
        "tooltip fade drained, got {}",
        state.fade
    );
}

#[test]
fn sync_banner_at_rest_does_not_mark_the_transition() {
    let mut app = single_system_app(|app| {
        app.add_systems(Update, sync_banner_transition_nodes_system);
    });
    let banner = app
        .world_mut()
        .spawn((
            Md3BannerTransition::default(),
            UiTransform::default(),
            Node::default(),
        ))
        .id();
    app.world_mut().spawn((
        bevy::ecs::hierarchy::ChildOf(banner),
        Md3BannerClipContent,
        ComputedNode {
            size: Vec2::new(400.0, 100.0),
            ..ComputedNode::default()
        },
    ));
    let marks = settled_marks(&mut app, 5, 60);
    assert_eq!(marks.banner, 0);
    #[allow(deprecated)]
    let measured = app
        .world()
        .get::<Md3BannerTransition>(banner)
        .expect("banner transition")
        .measured_height_dp;
    assert!(
        (measured - 100.0).abs() < 1e-4,
        "height learned, got {measured}"
    );
}

#[test]
fn sync_banner_learns_a_changed_height_and_marks_then() {
    let mut app = single_system_app(|app| {
        app.add_systems(Update, sync_banner_transition_nodes_system);
    });
    let banner = app
        .world_mut()
        .spawn((
            Md3BannerTransition::default(),
            UiTransform::default(),
            Node::default(),
        ))
        .id();
    let content = app
        .world_mut()
        .spawn((
            bevy::ecs::hierarchy::ChildOf(banner),
            Md3BannerClipContent,
            ComputedNode {
                size: Vec2::new(400.0, 100.0),
                ..ComputedNode::default()
            },
        ))
        .id();
    for _ in 0..5 {
        app.update();
    }
    app.world_mut().entity_mut(content).insert(ComputedNode {
        size: Vec2::new(400.0, 200.0),
        ..ComputedNode::default()
    });
    reset_marks(&mut app);
    app.update();
    assert!(
        app.world().resource::<Marked>().banner > 0,
        "changed measured height marks the transition"
    );
    let measured = app
        .world()
        .get::<Md3BannerTransition>(banner)
        .expect("banner transition")
        .measured_height_dp;
    assert!(
        (measured - 200.0).abs() < 1e-4,
        "new height learned, got {measured}"
    );
}
