//! Regression tests for issue #62 (Material side): a resting
//! `Md3RefreshIndicator` must not mark its state or painted nodes
//! changed on idle frames. A probe in `Last` counts `Changed` for
//! the state, surface opacity/transform/visibility, and the ring
//! and arrow transforms; after settling every count must be zero,
//! while pull/snap/spin/done changes still land in the same frame.

use bevy::app::{App, Last};
use bevy::ecs::query::{Changed, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, ResMut};
use bevy::prelude::{Entity, Visibility};
use bevy::ui::UiTransform;

use bevy_ui_foundation::UiOpacity;
use bevy_ui_material::components::communication::refresh::{
    Md3RefreshIndicatorNode, Md3RefreshRingNode,
};
use bevy_ui_material::components::communication::{
    Md3RefreshArrowNode, Md3RefreshIndicator, Md3RefreshIndicatorState, Md3RefreshPhase,
};

use super::EPS;
use super::common::{assert_close, pump, spawn_widget, test_app_with_raised_clamp};

/// One frame of `Changed` counts across the refresh entities.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct IdleCounts {
    state: usize,
    surface_opacity: usize,
    surface_transform: usize,
    surface_visibility: usize,
    ring_transform: usize,
    arrow_transform: usize,
}

/// Per-frame probe results, filled by the probe running in `Last`.
#[derive(Resource, Default)]
struct IdleProbe {
    frames: Vec<IdleCounts>,
}

#[allow(clippy::too_many_arguments)]
fn probe_idle(
    mut probe: ResMut<IdleProbe>,
    state: Query<(), Changed<Md3RefreshIndicatorState>>,
    surface_opacity: Query<(), (With<Md3RefreshIndicatorNode>, Changed<UiOpacity>)>,
    surface_transform: Query<(), (With<Md3RefreshIndicatorNode>, Changed<UiTransform>)>,
    surface_visibility: Query<(), (With<Md3RefreshIndicatorNode>, Changed<Visibility>)>,
    ring_transform: Query<(), (With<Md3RefreshRingNode>, Changed<UiTransform>)>,
    arrow_transform: Query<(), (With<Md3RefreshArrowNode>, Changed<UiTransform>)>,
) {
    probe.frames.push(IdleCounts {
        state: state.iter().count(),
        surface_opacity: surface_opacity.iter().count(),
        surface_transform: surface_transform.iter().count(),
        surface_visibility: surface_visibility.iter().count(),
        ring_transform: ring_transform.iter().count(),
        arrow_transform: arrow_transform.iter().count(),
    });
}

fn idle_app() -> App {
    let mut app = test_app_with_raised_clamp();
    app.init_resource::<IdleProbe>();
    app.add_systems(Last, probe_idle);
    app
}

fn spawn_refresh(app: &mut App) -> Entity {
    spawn_widget(app, |commands, parent, theme| {
        Md3RefreshIndicator::new()
            .with_container_extent(400.0)
            .spawn(commands, parent, theme)
    })
}

fn clear_probe(app: &mut App) {
    app.world_mut().resource_mut::<IdleProbe>().frames.clear();
}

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

fn state_of(app: &App, entity: Entity) -> Md3RefreshIndicatorState {
    app.world()
        .get::<Md3RefreshIndicatorState>(entity)
        .expect("refresh state")
        .clone()
}

#[test]
fn idle_refresh_indicator_marks_nothing_changed() {
    let mut app = idle_app();
    let _refresh = spawn_refresh(&mut app);

    for _ in 0..6 {
        pump(&mut app, 0.016);
    }
    clear_probe(&mut app);
    for _ in 0..6 {
        pump(&mut app, 0.016);
    }
    assert_idle(&app, "idle refresh indicator");
}

#[test]
fn held_pull_lands_same_frame_then_marks_nothing() {
    let mut app = idle_app();
    let refresh = spawn_refresh(&mut app);
    for _ in 0..4 {
        pump(&mut app, 0.016);
    }

    // Drag extent is 25% of the 400 dp container (100 dp), so a
    // 21.5 dp pull is progress 0.215 and grows the arrowhead to the
    // Interval midpoint, all within the frame it is reported.
    app.world_mut()
        .entity_mut(refresh)
        .get_mut::<Md3RefreshIndicatorState>()
        .expect("refresh state")
        .set_pull_distance(21.5);
    pump(&mut app, 0.0);
    let state = state_of(&app, refresh);
    assert_eq!(state.phase, Md3RefreshPhase::Drag);
    assert_close(state.painted_opacity(), 0.215, EPS, "drag opacity");

    // Holding the same pull steady must stay silent afterwards.
    clear_probe(&mut app);
    for _ in 0..4 {
        pump(&mut app, 0.016);
    }
    assert_idle(&app, "held drag");
}

#[test]
fn snap_spin_done_land_and_settled_frames_mark_nothing() {
    let mut app = idle_app();
    let refresh = spawn_refresh(&mut app);
    for _ in 0..4 {
        pump(&mut app, 0.016);
    }

    // Arm at the full drag extent and begin the refresh: the snap
    // runs to the resting displacement, then the ring spins.
    app.world_mut()
        .entity_mut(refresh)
        .get_mut::<Md3RefreshIndicatorState>()
        .expect("refresh state")
        .set_pull_distance(100.0);
    assert!(
        app.world_mut()
            .entity_mut(refresh)
            .get_mut::<Md3RefreshIndicatorState>()
            .expect("refresh state")
            .begin_refresh()
    );
    for _ in 0..20 {
        pump(&mut app, 0.016);
    }
    let spinning = state_of(&app, refresh);
    assert_eq!(spinning.phase, Md3RefreshPhase::Refreshing);
    assert_close(spinning.painted_opacity(), 1.0, EPS, "refresh opacity");
    let angle = spinning.spin_radians;
    pump(&mut app, 0.016);
    assert!(
        (state_of(&app, refresh).spin_radians - angle).abs() > EPS,
        "spin advances while refreshing"
    );

    // Finishing drains the done scale-out back to idle; once settled,
    // idle frames must be silent again.
    app.world_mut()
        .entity_mut(refresh)
        .get_mut::<Md3RefreshIndicatorState>()
        .expect("refresh state")
        .finish_refresh();
    for _ in 0..40 {
        pump(&mut app, 0.016);
        if state_of(&app, refresh).phase == Md3RefreshPhase::Idle {
            break;
        }
    }
    assert_eq!(state_of(&app, refresh).phase, Md3RefreshPhase::Idle);
    clear_probe(&mut app);
    for _ in 0..6 {
        pump(&mut app, 0.016);
    }
    assert_idle(&app, "settled after done");
}
