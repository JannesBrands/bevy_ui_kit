//! Audit regression tests for foundation motion samples (batch 11-13).
//!
//! These tests encode the shared-code expectations behind the sample
//! findings. Tests that fail here document a shared-code handoff: the
//! sample-side workarounds live in `widget_samples`, but the underlying
//! `bevy_ui_foundation` behaviour still needs fixing.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp
)]

use std::time::Duration;

use bevy::MinimalPlugins;
use bevy::app::App;
use bevy::ecs::observer::On;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::ResMut;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy::ui::{ComputedNode, Node, Val};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{
    AnimatedBoxState, AnimatedPrimitiveCompleted, MotionDriver, SpringDescription,
};

#[derive(Resource, Default)]
struct CompletionLog {
    events: Vec<Entity>,
}

fn motion_app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, UiFoundationPlugin));
    app.init_resource::<CompletionLog>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            100,
        )));
    app.add_observer(
        |event: On<AnimatedPrimitiveCompleted>, mut log: ResMut<CompletionLog>| {
            log.events.push(event.entity);
        },
    );
    app
}

fn px(value: Val) -> f32 {
    match value {
        Val::Px(v) => v,
        other => panic!("expected Val::Px, got {other:?}"),
    }
}

/// FND-M01 (batch 11): switching a timed-expanded `AnimatedBox` to a
/// spring driver via `set_driver` must not snap back to the stale
/// spawn springs. The next spring retarget has to start from the
/// rendered (timed) size.
#[test]
fn animated_box_set_driver_spring_preserves_rendered_size() {
    let mut app = motion_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedBox::new(0.45)
            .size_px(140.0, 76.0)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    app.update(); // baseline
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedBoxState>()
        .unwrap()
        .set_target_size(250.0, 124.0);
    for _ in 0..6 {
        app.update();
    }
    let rendered = app
        .world()
        .entity(entity)
        .get::<AnimatedBoxState>()
        .unwrap()
        .width_value();
    assert!(
        (rendered.unwrap_or(-1.0) - 250.0).abs() < 1.0,
        "timed expand must settle at 250, got {rendered:?}"
    );

    // Switch driver and retarget back: the spring must start from the
    // rendered 250 px pose, not snap to the spawn 140 px spring value.
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedBoxState>()
        .unwrap()
        .set_driver(MotionDriver::spring(SpringDescription::new(
            1.0, 320.0, 20.0,
        )));
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedBoxState>()
        .unwrap()
        .set_target_size(140.0, 76.0);

    let after = app
        .world()
        .entity(entity)
        .get::<AnimatedBoxState>()
        .unwrap()
        .width_value();
    assert!(
        after.unwrap_or(-1.0) > 200.0,
        "spring retarget snapped to {after:?}; the rendered 250px pose must be the start"
    );
}

/// FND-M11 (batch 12): a zero `ComputedNode` size is not a measurement.
/// `AnimatedSize` must not pin the container to 0x0 on the first frame,
/// and the first real measurement must pin without a completion event.
#[test]
fn animated_size_ignores_zero_measurement_and_no_spurious_completion() {
    let mut app = motion_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedSize::new(0.2)
            .curve(EasingCurve::Linear)
            .child(Container::new().size_px(150.0, 84.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let child = app.world().entity(entity).get::<Children>().unwrap()[0];

    // First frame: child has no real layout yet (ComputedNode zero).
    app.update();
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert_ne!(
        node.width,
        Val::Px(0.0),
        "zero measurement must not pin the container width to 0"
    );
    assert_ne!(
        node.height,
        Val::Px(0.0),
        "zero measurement must not pin the container height to 0"
    );

    // First real measurement pins settled, without completion.
    app.world_mut().entity_mut(child).insert(ComputedNode {
        size: Vec2::new(150.0, 84.0),
        inverse_scale_factor: 1.0,
        ..ComputedNode::default()
    });
    app.update();
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert_eq!(node.width, Val::Px(150.0));
    assert_eq!(node.height, Val::Px(84.0));
    assert!(
        app.world().resource::<CompletionLog>().events.is_empty(),
        "first measurement must not emit completion, got {:?}",
        app.world().resource::<CompletionLog>().events
    );
}

/// Batch 13 S4: an `InkWell` spawned through the shared gesture-surface
/// path must be a sequential tab stop (`TabIndex(0)`), like
/// `FocusSurface` surfaces are.
#[test]
fn inkwell_spawn_is_tab_stop() {
    let mut app = motion_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = InkWell::new()
            .child(UiText::new("Open"))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    assert_eq!(
        app.world()
            .get::<bevy::input_focus::tab_navigation::TabIndex>(entity),
        Some(&bevy::input_focus::tab_navigation::TabIndex(0)),
        "InkWell button must spawn with TabIndex(0) so it is reachable by Tab"
    );
    let _ = px(Val::Px(0.0)); // keep helper referenced on all cfgs
}
